import { router, useForm } from '@inertiajs/react';
import { useEffect, useRef, useState } from 'react';

import AppLayout from '@/layouts/AppLayout';
import type { UserRecord } from '@/types';

interface FaceRegistrationProps {
    users: UserRecord[];
    active_model_name: string;
    active_model_version: string;
}

export default function FaceRegistrationIndex({
    users,
    active_model_name,
    active_model_version,
}: FaceRegistrationProps) {
    const [selectedUserId, setSelectedUserId] = useState<number>(users[0]?.id ?? 0);
    const [samples, setSamples] = useState<string[]>([]);
    const [cameraActive, setCameraActive] = useState(false);
    const [cameraError, setCameraError] = useState<string | null>(null);

    const videoRef = useRef<HTMLVideoElement | null>(null);
    const canvasRef = useRef<HTMLCanvasElement | null>(null);
    const streamRef = useRef<MediaStream | null>(null);

    const form = useForm<{ samples_base64: string[] }>({
        samples_base64: [],
    });

    const selectedUser = users.find((u) => u.id === selectedUserId) ?? null;

    useEffect(() => {
        return () => {
            stopCamera();
        };
    }, []);

    async function startCamera() {
        setCameraError(null);
        try {
            const stream = await navigator.mediaDevices.getUserMedia({
                video: { width: { ideal: 640 }, height: { ideal: 480 }, facingMode: 'user' },
                audio: false,
            });
            streamRef.current = stream;
            if (videoRef.current) {
                videoRef.current.srcObject = stream;
                await videoRef.current.play();
            }
            setCameraActive(true);
        } catch (err) {
            setCameraError(err instanceof Error ? err.message : 'Gagal mengakses kamera browser.');
        }
    }

    function stopCamera() {
        streamRef.current?.getTracks().forEach((track) => track.stop());
        streamRef.current = null;
        if (videoRef.current) {
            videoRef.current.srcObject = null;
        }
        setCameraActive(false);
    }

    function captureSample() {
        if (!videoRef.current || !canvasRef.current || samples.length >= 5) {
            return;
        }
        const video = videoRef.current;
        const canvas = canvasRef.current;
        canvas.width = video.videoWidth || 640;
        canvas.height = video.videoHeight || 480;
        const ctx = canvas.getContext('2d');
        if (!ctx) {
            return;
        }
        ctx.drawImage(video, 0, 0, canvas.width, canvas.height);
        const dataUrl = canvas.toDataURL('image/jpeg', 0.92);
        const next = [...samples, dataUrl];
        setSamples(next);
        form.setData('samples_base64', next);
    }

    function removeSample(index: number) {
        const next = samples.filter((_, i) => i !== index);
        setSamples(next);
        form.setData('samples_base64', next);
    }

    function submitRegistration() {
        if (!selectedUser || samples.length === 0) {
            return;
        }
        form.post(`/face-registration/${selectedUser.id}`, {
            onSuccess: () => {
                setSamples([]);
                form.setData('samples_base64', []);
            },
        });
    }

    function deleteBiometrics(user: UserRecord) {
        if (window.confirm(`Hapus seluruh data biometrik wajah untuk ${user.profile?.full_name ?? user.name}?`)) {
            router.delete(`/face-registration/${user.id}`);
        }
    }

    return (
        <AppLayout title="Registrasi Wajah" subtitle={`Model aktif: ${active_model_name} (${active_model_version})`}>
            <div className="grid grid-cols-1 gap-6 xl:grid-cols-3">
                {/* Webcam Capture Panel */}
                <section className="rounded-2xl border border-slate-200 bg-white p-6 shadow-xs xl:col-span-2">
                    <div className="flex flex-wrap items-end justify-between gap-4">
                        <div className="min-w-60 flex-1">
                            <label className="block text-xs font-semibold uppercase tracking-wide text-slate-500">
                                Pilih Pengguna
                            </label>
                            <select
                                value={selectedUserId}
                                onChange={(e) => {
                                    setSelectedUserId(Number(e.target.value));
                                    setSamples([]);
                                    form.setData('samples_base64', []);
                                }}
                                className="mt-1.5 w-full rounded-lg border border-slate-300 px-3 py-2 text-sm"
                            >
                                {users.map((u) => (
                                    <option key={u.id} value={u.id}>
                                        {u.profile?.employee_number ?? `USR-${u.id}`} — {u.profile?.full_name ?? u.name}
                                        {u.face_profile ? ' (Sudah Terdaftar)' : ''}
                                    </option>
                                ))}
                            </select>
                        </div>

                        <div className="flex gap-2">
                            {!cameraActive ? (
                                <button
                                    type="button"
                                    onClick={() => void startCamera()}
                                    className="rounded-lg bg-slate-900 px-4 py-2 text-sm font-medium text-white hover:bg-slate-800"
                                >
                                    Aktifkan Kamera
                                </button>
                            ) : (
                                <>
                                    <button
                                        type="button"
                                        onClick={captureSample}
                                        disabled={samples.length >= 5}
                                        className="rounded-lg bg-emerald-600 px-4 py-2 text-sm font-medium text-white hover:bg-emerald-500 disabled:opacity-50"
                                    >
                                        Ambil Sampel ({samples.length}/5)
                                    </button>
                                    <button
                                        type="button"
                                        onClick={stopCamera}
                                        className="rounded-lg border border-slate-300 px-3 py-2 text-sm font-medium text-slate-700 hover:bg-slate-50"
                                    >
                                        Matikan
                                    </button>
                                </>
                            )}
                        </div>
                    </div>

                    {cameraError && (
                        <div className="mt-4 rounded-xl border border-rose-200 bg-rose-50 px-4 py-3 text-sm text-rose-700">
                            {cameraError}
                        </div>
                    )}

                    <div className="relative mt-5 overflow-hidden rounded-2xl bg-slate-950 aspect-video">
                        <video ref={videoRef} muted playsInline className="h-full w-full object-cover" />
                        {!cameraActive && (
                            <div className="absolute inset-0 flex flex-col items-center justify-center text-slate-400">
                                <p className="text-sm font-medium">Kamera belum aktif</p>
                                <p className="mt-1 text-xs">
                                    Klik &quot;Aktifkan Kamera&quot; lalu ambil 3–5 sampel wajah dari sudut sedikit
                                    berbeda.
                                </p>
                            </div>
                        )}
                        {cameraActive && (
                            <div className="pointer-events-none absolute inset-0 flex items-center justify-center">
                                <div className="h-56 w-44 rounded-full border-2 border-dashed border-emerald-400/80" />
                            </div>
                        )}
                    </div>
                    <canvas ref={canvasRef} className="hidden" />

                    {/* Captured Samples Strip */}
                    <div className="mt-5">
                        <div className="flex items-center justify-between">
                            <h3 className="text-sm font-semibold text-slate-800">
                                Sampel Wajah Diambil ({samples.length}/5)
                            </h3>
                            <button
                                type="button"
                                onClick={submitRegistration}
                                disabled={!selectedUser || samples.length === 0 || form.processing}
                                className="rounded-lg bg-emerald-600 px-4 py-2 text-sm font-semibold text-white hover:bg-emerald-500 disabled:cursor-not-allowed disabled:opacity-50"
                            >
                                {form.processing
                                    ? 'Mengekstrak Embedding...'
                                    : selectedUser?.face_profile
                                      ? 'Registrasi Ulang Wajah'
                                      : 'Simpan Registrasi Wajah'}
                            </button>
                        </div>

                        {((form.errors as Record<string, string | undefined>).samples ||
                            form.errors.samples_base64) && (
                            <p className="mt-2 text-xs text-rose-600">
                                {(form.errors as Record<string, string | undefined>).samples ??
                                    form.errors.samples_base64}
                            </p>
                        )}

                        <div className="mt-3 grid grid-cols-5 gap-3">
                            {samples.map((src, idx) => (
                                <div
                                    key={idx}
                                    className="group relative overflow-hidden rounded-xl border border-slate-200"
                                >
                                    <img
                                        src={src}
                                        alt={`Sampel ${idx + 1}`}
                                        className="aspect-square w-full object-cover"
                                    />
                                    <button
                                        type="button"
                                        onClick={() => removeSample(idx)}
                                        className="absolute top-1 right-1 rounded-full bg-slate-950/75 px-2 py-0.5 text-[10px] text-white opacity-90 hover:bg-rose-600"
                                    >
                                        Hapus
                                    </button>
                                </div>
                            ))}
                        </div>
                    </div>
                </section>

                {/* Registered Users Status List */}
                <section className="rounded-2xl border border-slate-200 bg-white p-6 shadow-xs">
                    <h2 className="text-base font-semibold text-slate-900">Status Biometrik Pengguna</h2>
                    <p className="text-xs text-slate-500">Embedding disimpan terenkripsi di penyimpanan privat</p>

                    <div className="mt-4 max-h-[32rem] divide-y divide-slate-100 overflow-y-auto">
                        {users.map((u) => (
                            <div key={u.id} className="flex items-center justify-between gap-2 py-3">
                                <div className="min-w-0">
                                    <p className="truncate text-sm font-medium text-slate-900">
                                        {u.profile?.full_name ?? u.name}
                                    </p>
                                    <p className="truncate text-xs text-slate-500">
                                        {u.face_profile
                                            ? `${u.face_profile.sample_count} sampel · ${u.face_profile.model_version}`
                                            : 'Belum terdaftar'}
                                    </p>
                                </div>
                                {u.face_profile ? (
                                    <button
                                        type="button"
                                        onClick={() => deleteBiometrics(u)}
                                        className="shrink-0 rounded-md border border-rose-200 px-2.5 py-1 text-xs font-medium text-rose-700 hover:bg-rose-50"
                                    >
                                        Hapus
                                    </button>
                                ) : (
                                    <button
                                        type="button"
                                        onClick={() => setSelectedUserId(u.id)}
                                        className="shrink-0 rounded-md border border-slate-200 px-2.5 py-1 text-xs font-medium text-slate-700 hover:bg-slate-50"
                                    >
                                        Pilih
                                    </button>
                                )}
                            </div>
                        ))}
                    </div>
                </section>
            </div>
        </AppLayout>
    );
}
