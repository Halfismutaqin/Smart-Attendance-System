import { Head, Link } from '@inertiajs/react';
import { useCallback, useEffect, useRef, useState } from 'react';

interface KioskIndexProps {
    device_code: string;
    device_name: string;
    device_location: string;
    today: string;
    timezone: string;
}

interface ScanApiResponse {
    success: boolean;
    status: string;
    message: string;
    data?: {
        user_name: string;
        attendance_type: string;
        timestamp: string;
        late_minutes?: number | null;
        similarity?: number | null;
    };
}

interface RecentScanItem {
    id: number;
    user_name: string;
    attendance_type: string;
    status: string;
    time: string;
}

function readCookie(name: string): string | null {
    const prefix = `${name}=`;
    for (const part of document.cookie.split(';')) {
        const trimmed = part.trim();
        if (trimmed.startsWith(prefix)) {
            return decodeURIComponent(trimmed.slice(prefix.length));
        }
    }
    return null;
}

function playBeep(kind: 'success' | 'warning') {
    try {
        const AudioCtx =
            window.AudioContext ||
            (window as unknown as { webkitAudioContext: typeof AudioContext }).webkitAudioContext;
        if (!AudioCtx) {
            return;
        }
        const ctx = new AudioCtx();
        const osc = ctx.createOscillator();
        const gain = ctx.createGain();
        osc.connect(gain);
        gain.connect(ctx.destination);

        if (kind === 'success') {
            osc.frequency.setValueAtTime(880, ctx.currentTime);
            osc.frequency.setValueAtTime(1320, ctx.currentTime + 0.08);
            gain.gain.setValueAtTime(0.12, ctx.currentTime);
            gain.gain.exponentialRampToValueAtTime(0.001, ctx.currentTime + 0.28);
            osc.start();
            osc.stop(ctx.currentTime + 0.28);
        } else {
            osc.frequency.setValueAtTime(320, ctx.currentTime);
            gain.gain.setValueAtTime(0.1, ctx.currentTime);
            gain.gain.exponentialRampToValueAtTime(0.001, ctx.currentTime + 0.22);
            osc.start();
            osc.stop(ctx.currentTime + 0.22);
        }
    } catch {
        // Audio playback may be blocked until first user interaction on some tablets
    }
}

export default function KioskIndex({ device_code, device_name, device_location, today }: KioskIndexProps) {
    const [clock, setClock] = useState('');
    const [dateLabel, setDateLabel] = useState(today);
    const [cameraReady, setCameraReady] = useState(false);
    const [cameraError, setCameraError] = useState<string | null>(null);
    const [autoMode, setAutoMode] = useState(true);
    const [scanning, setScanning] = useState(false);
    const [banner, setBanner] = useState<ScanApiResponse | null>(null);
    const [recentScans, setRecentScans] = useState<RecentScanItem[]>([]);

    const videoRef = useRef<HTMLVideoElement | null>(null);
    const canvasRef = useRef<HTMLCanvasElement | null>(null);
    const streamRef = useRef<MediaStream | null>(null);
    const scanningRef = useRef(false);
    const cooldownUntilRef = useRef(0);
    const bannerTimerRef = useRef<number | null>(null);

    const stopCamera = useCallback(() => {
        streamRef.current?.getTracks().forEach((track) => track.stop());
        streamRef.current = null;
        if (videoRef.current) {
            videoRef.current.srcObject = null;
        }
        setCameraReady(false);
    }, []);

    const startCamera = useCallback(async () => {
        setCameraError(null);
        try {
            const stream = await navigator.mediaDevices.getUserMedia({
                video: {
                    width: { ideal: 960 },
                    height: { ideal: 720 },
                    facingMode: 'user',
                },
                audio: false,
            });
            streamRef.current = stream;
            if (videoRef.current) {
                videoRef.current.srcObject = stream;
                await videoRef.current.play();
            }
            setCameraReady(true);
        } catch (err) {
            setCameraError(
                err instanceof Error
                    ? err.message
                    : 'Kamera tidak dapat diakses. Izinkan akses kamera pada browser tablet.',
            );
        }
    }, []);

    const runScan = useCallback(
        async (isAuto: boolean) => {
            if (scanningRef.current || !videoRef.current || !canvasRef.current) {
                return;
            }
            if (isAuto && Date.now() < cooldownUntilRef.current) {
                return;
            }
            const video = videoRef.current;
            if (video.readyState < 2 || video.videoWidth === 0) {
                return;
            }

            const canvas = canvasRef.current;
            canvas.width = video.videoWidth;
            canvas.height = video.videoHeight;
            const ctx = canvas.getContext('2d');
            if (!ctx) {
                return;
            }
            ctx.drawImage(video, 0, 0, canvas.width, canvas.height);
            const dataUrl = canvas.toDataURL('image/jpeg', 0.88);

            scanningRef.current = true;
            setScanning(true);

            try {
                const xsrf = readCookie('XSRF-TOKEN');
                const headers: Record<string, string> = {
                    'Content-Type': 'application/json',
                    Accept: 'application/json',
                };
                if (xsrf) {
                    headers['X-XSRF-TOKEN'] = xsrf;
                }

                const res = await fetch('/kiosk/scan', {
                    method: 'POST',
                    credentials: 'same-origin',
                    headers,
                    body: JSON.stringify({
                        device_code,
                        image_base64: dataUrl,
                        auto_scan: isAuto,
                    }),
                });

                const payload = (await res.json()) as ScanApiResponse;

                // Stay quietly in standby when no face is in frame during auto-scan
                if (isAuto && payload.status === 'no_face') {
                    return;
                }

                setBanner(payload);
                if (bannerTimerRef.current) {
                    window.clearTimeout(bannerTimerRef.current);
                }

                if (payload.success && payload.data) {
                    playBeep('success');
                    cooldownUntilRef.current = Date.now() + 4500;
                    setRecentScans((prev) => [
                        {
                            id: Date.now(),
                            user_name: payload.data!.user_name,
                            attendance_type: payload.data!.attendance_type,
                            status: payload.status,
                            time: new Date().toLocaleTimeString('id-ID', {
                                hour: '2-digit',
                                minute: '2-digit',
                                second: '2-digit',
                            }),
                        },
                        ...prev.slice(0, 4),
                    ]);
                    bannerTimerRef.current = window.setTimeout(() => setBanner(null), 4500);
                } else {
                    playBeep('warning');
                    cooldownUntilRef.current = Date.now() + 3000;
                    bannerTimerRef.current = window.setTimeout(() => setBanner(null), 3000);
                }
            } catch (err) {
                if (!isAuto) {
                    setBanner({
                        success: false,
                        status: 'error',
                        message: err instanceof Error ? err.message : 'Koneksi ke server terputus.',
                    });
                }
            } finally {
                scanningRef.current = false;
                setScanning(false);
            }
        },
        [device_code],
    );

    // Live clock + auto-start camera on mount
    useEffect(() => {
        const updateTime = () => {
            const now = new Date();
            setClock(
                now.toLocaleTimeString('id-ID', {
                    hour: '2-digit',
                    minute: '2-digit',
                    second: '2-digit',
                }),
            );
            setDateLabel(
                now.toLocaleDateString('id-ID', {
                    weekday: 'long',
                    day: 'numeric',
                    month: 'long',
                    year: 'numeric',
                }),
            );
        };
        updateTime();
        const clockId = window.setInterval(updateTime, 1000);
        void startCamera();

        return () => {
            window.clearInterval(clockId);
            if (bannerTimerRef.current) {
                window.clearTimeout(bannerTimerRef.current);
            }
            stopCamera();
        };
    }, [startCamera, stopCamera]);

    // Continuous automatic face scanning loop for tablet kiosk
    useEffect(() => {
        if (!cameraReady || !autoMode) {
            return;
        }
        const interval = window.setInterval(() => {
            void runScan(true);
        }, 2000);
        return () => window.clearInterval(interval);
    }, [cameraReady, autoMode, runScan]);

    const frameRingColor = banner
        ? banner.success
            ? 'border-emerald-400 shadow-[0_0_40px_rgba(16,185,129,0.5)]'
            : banner.status === 'duplicate'
              ? 'border-amber-400 shadow-[0_0_40px_rgba(251,191,36,0.45)]'
              : 'border-rose-500 shadow-[0_0_40px_rgba(244,63,94,0.45)]'
        : scanning
          ? 'border-sky-400 animate-pulse'
          : 'border-emerald-400/75';

    return (
        <>
            <Head title="Terminal Absensi Wajah — Smart Attendance System" />
            <div className="flex min-h-screen flex-col bg-slate-950 text-white select-none">
                {/* Top Status Bar */}
                <header className="flex flex-wrap items-center justify-between gap-4 border-b border-slate-800/80 bg-slate-900/70 px-6 py-4 backdrop-blur">
                    <div className="flex items-center gap-3">
                        <span className="flex h-3 w-3 rounded-full bg-emerald-400 shadow-[0_0_12px_rgba(52,211,153,0.9)]" />
                        <div>
                            <h1 className="text-lg font-semibold tracking-tight text-white">{device_name}</h1>
                            <p className="text-xs text-slate-400">
                                {device_location} · <span className="font-mono">{device_code}</span>
                            </p>
                        </div>
                    </div>

                    <div className="flex items-center gap-6">
                        <div className="text-right">
                            <div className="font-mono text-2xl font-bold tracking-wider text-emerald-400 sm:text-3xl">
                                {clock || '--:--:--'}
                            </div>
                            <div className="text-xs text-slate-400">{dateLabel}</div>
                        </div>
                        <Link
                            href="/login"
                            className="rounded-lg border border-slate-700 bg-slate-900 px-3 py-1.5 text-xs font-medium text-slate-300 transition hover:border-slate-500 hover:text-white"
                        >
                            Admin
                        </Link>
                    </div>
                </header>

                {/* Main Fullscreen Tablet Stage */}
                <main className="mx-auto flex w-full max-w-5xl flex-1 flex-col items-center justify-center gap-6 p-4 sm:p-8">
                    <div className="relative aspect-4/3 w-full max-w-3xl overflow-hidden rounded-3xl border border-slate-800 bg-black shadow-2xl sm:aspect-video">
                        <video ref={videoRef} muted playsInline className="h-full w-full -scale-x-100 object-cover" />

                        {!cameraReady && (
                            <div className="absolute inset-0 flex flex-col items-center justify-center gap-3 bg-slate-950/90 p-6 text-center">
                                <p className="text-base font-medium text-slate-200">
                                    {cameraError ?? 'Menghubungkan ke kamera tablet...'}
                                </p>
                                <button
                                    type="button"
                                    onClick={() => void startCamera()}
                                    className="rounded-xl bg-emerald-500 px-5 py-2.5 text-sm font-semibold text-slate-950 hover:bg-emerald-400"
                                >
                                    Aktifkan Kamera
                                </button>
                            </div>
                        )}

                        {/* Face Alignment Oval Guide */}
                        {cameraReady && (
                            <div className="pointer-events-none absolute inset-0 flex flex-col items-center justify-center">
                                <div
                                    className={`h-64 w-52 rounded-full border-4 border-dashed transition-all sm:h-72 sm:w-56 ${frameRingColor}`}
                                />
                                {!banner && (
                                    <div className="mt-4 rounded-full bg-slate-950/75 px-4 py-1.5 text-xs font-medium text-slate-200 backdrop-blur">
                                        {scanning
                                            ? 'Mendeteksi wajah...'
                                            : autoMode
                                              ? 'Arahkan wajah ke bingkai — absen otomatis aktif'
                                              : 'Mode otomatis dijeda — tekan tombol Scan'}
                                    </div>
                                )}
                            </div>
                        )}

                        {/* Big Visual Overlay Result */}
                        {banner && (
                            <div className="absolute inset-x-4 bottom-4 sm:inset-x-8 sm:bottom-6">
                                <div
                                    className={`rounded-2xl border px-6 py-4 shadow-2xl backdrop-blur-md ${
                                        banner.success
                                            ? 'border-emerald-400/60 bg-emerald-950/90 text-emerald-50'
                                            : banner.status === 'duplicate'
                                              ? 'border-amber-400/60 bg-amber-950/90 text-amber-50'
                                              : 'border-rose-400/60 bg-rose-950/90 text-rose-50'
                                    }`}
                                >
                                    <div className="flex flex-wrap items-center justify-between gap-3">
                                        <div>
                                            <p className="text-lg font-bold tracking-tight sm:text-xl">
                                                {banner.success && banner.data
                                                    ? `${banner.data.user_name} — ${
                                                          banner.data.attendance_type === 'check_out'
                                                              ? 'Check-Out Berhasil'
                                                              : 'Check-In Berhasil'
                                                      }`
                                                    : banner.message}
                                            </p>
                                            {banner.success && banner.data && (
                                                <p className="mt-1 text-xs text-emerald-200 sm:text-sm">
                                                    Status: <strong className="uppercase">{banner.status}</strong>
                                                    {banner.data.late_minutes
                                                        ? ` (Terlambat ${banner.data.late_minutes} menit)`
                                                        : ''}
                                                    {typeof banner.data.similarity === 'number'
                                                        ? ` · Kemiripan ${(banner.data.similarity * 100).toFixed(1)}%`
                                                        : ''}
                                                </p>
                                            )}
                                        </div>
                                        <span className="rounded-full bg-white/15 px-3 py-1 font-mono text-xs font-semibold uppercase">
                                            {banner.status}
                                        </span>
                                    </div>
                                </div>
                            </div>
                        )}
                    </div>
                    <canvas ref={canvasRef} className="hidden" />

                    {/* Controls Bar */}
                    <div className="flex flex-wrap items-center justify-center gap-3">
                        <button
                            type="button"
                            onClick={() => setAutoMode((prev) => !prev)}
                            className={`rounded-xl px-4 py-2.5 text-sm font-semibold transition ${
                                autoMode
                                    ? 'bg-emerald-500/20 text-emerald-300 ring-1 ring-emerald-500/40'
                                    : 'bg-slate-800 text-slate-300 ring-1 ring-slate-700'
                            }`}
                        >
                            Deteksi Otomatis: {autoMode ? 'AKTIF' : 'JEDA'}
                        </button>

                        <button
                            type="button"
                            disabled={!cameraReady || scanning}
                            onClick={() => void runScan(false)}
                            className="rounded-xl bg-emerald-500 px-5 py-2.5 text-sm font-semibold text-slate-950 transition hover:bg-emerald-400 disabled:opacity-50"
                        >
                            {scanning ? 'Memindai...' : 'Scan Sekarang'}
                        </button>
                    </div>

                    {/* Recent Session Confirmations (local tablet session only, no leaked DB list) */}
                    {recentScans.length > 0 && (
                        <div className="w-full max-w-3xl rounded-2xl border border-slate-800 bg-slate-900/60 p-4">
                            <p className="mb-2 text-xs font-semibold uppercase tracking-wider text-slate-400">
                                Baru Saja Absen di Terminal Ini
                            </p>
                            <div className="flex flex-wrap gap-2">
                                {recentScans.map((item) => (
                                    <div
                                        key={item.id}
                                        className="flex items-center gap-2 rounded-xl border border-emerald-500/30 bg-emerald-500/10 px-3 py-1.5 text-xs"
                                    >
                                        <span className="font-semibold text-white">{item.user_name}</span>
                                        <span className="text-emerald-300">
                                            {item.attendance_type === 'check_out' ? 'Pulang' : 'Masuk'}
                                        </span>
                                        <span className="font-mono text-slate-400">{item.time}</span>
                                    </div>
                                ))}
                            </div>
                        </div>
                    )}
                </main>
            </div>
        </>
    );
}
