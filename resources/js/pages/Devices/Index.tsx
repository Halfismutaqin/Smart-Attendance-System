import { router, useForm, usePage } from '@inertiajs/react';
import { useState, type FormEvent } from 'react';

import AppLayout from '@/layouts/AppLayout';
import type { DeviceLogRecord, DeviceSummary, SharedPageProps } from '@/types';

interface DevicesIndexProps {
    devices: DeviceSummary[];
    recent_logs: DeviceLogRecord[];
}

interface GeneratedKeyFlash {
    device_id: string;
    key_name: string;
    api_key: string;
}

export default function DevicesIndex({ devices, recent_logs }: DevicesIndexProps) {
    const page = usePage<SharedPageProps>();
    const flash = (page as { flash?: Record<string, unknown> }).flash ?? {};
    const generatedKey =
        flash.generated_api_key && typeof flash.generated_api_key === 'object'
            ? (flash.generated_api_key as GeneratedKeyFlash)
            : null;

    const [copied, setCopied] = useState(false);

    const createForm = useForm({
        device_id: '',
        name: '',
        location: '',
        firmware_version: '1.0.0',
        is_active: true,
    });

    function submitDevice(e: FormEvent) {
        e.preventDefault();
        createForm.post('/devices', {
            onSuccess: () => createForm.reset('device_id', 'name', 'location'),
        });
    }

    function createNewKey(deviceId: number) {
        const name = window.prompt('Nama API Key baru:', 'ESP32-CAM Key');
        if (name && name.trim()) {
            router.post(`/devices/${deviceId}/keys`, { name: name.trim() });
        }
    }

    function copyApiKey(key: string) {
        void navigator.clipboard.writeText(key);
        setCopied(true);
        setTimeout(() => setCopied(false), 2000);
    }

    return (
        <AppLayout
            title="Perangkat ESP32-CAM"
            subtitle="Kelola perangkat kamera, API key, status heartbeat, firmware, dan log perangkat"
        >
            {/* One-Time API Key Reveal Banner */}
            {generatedKey && (
                <div className="mb-6 rounded-2xl border border-amber-300 bg-amber-50 p-5 shadow-xs">
                    <div className="flex flex-wrap items-center justify-between gap-3">
                        <div>
                            <h3 className="text-sm font-semibold text-amber-900">
                                API Key Baru Dibuat ({generatedKey.device_id} — {generatedKey.key_name})
                            </h3>
                            <p className="text-xs text-amber-800">
                                Salin dan tempel ke <code className="font-mono">config.h</code> ESP32-CAM sekarang.
                                Kunci ini tidak akan ditampilkan lagi.
                            </p>
                        </div>
                        <button
                            type="button"
                            onClick={() => copyApiKey(generatedKey.api_key)}
                            className="rounded-lg bg-amber-900 px-3 py-1.5 text-xs font-semibold text-white hover:bg-amber-800"
                        >
                            {copied ? 'Tersalin!' : 'Salin API Key'}
                        </button>
                    </div>
                    <pre className="mt-3 overflow-x-auto rounded-lg bg-slate-950 p-3 font-mono text-xs text-emerald-400">
                        {generatedKey.api_key}
                    </pre>
                </div>
            )}

            <div className="grid grid-cols-1 gap-6 xl:grid-cols-3">
                {/* Devices List */}
                <section className="space-y-4 xl:col-span-2">
                    {devices.map(({ device, effective_status, api_keys }) => (
                        <div key={device.id} className="rounded-2xl border border-slate-200 bg-white p-5 shadow-xs">
                            <div className="flex flex-wrap items-start justify-between gap-3">
                                <div>
                                    <div className="flex items-center gap-2">
                                        <span
                                            className={`h-2.5 w-2.5 rounded-full ${
                                                effective_status === 'online'
                                                    ? 'bg-emerald-500'
                                                    : effective_status === 'maintenance'
                                                      ? 'bg-amber-500'
                                                      : 'bg-slate-400'
                                            }`}
                                        />
                                        <h3 className="text-base font-semibold text-slate-900">{device.name}</h3>
                                        <span className="rounded-md bg-slate-100 px-2 py-0.5 font-mono text-xs text-slate-700">
                                            {device.device_id}
                                        </span>
                                    </div>
                                    <p className="mt-1 text-xs text-slate-500">
                                        Lokasi: {device.location} · Firmware: {device.firmware_version ?? '-'} · IP:{' '}
                                        {device.ip_address ?? '-'}
                                    </p>
                                    <p className="mt-0.5 text-xs text-slate-400">
                                        Heartbeat terakhir:{' '}
                                        {device.last_heartbeat_at
                                            ? new Date(device.last_heartbeat_at).toLocaleString('id-ID')
                                            : 'Belum pernah'}
                                    </p>
                                </div>
                                <div className="flex gap-2">
                                    <button
                                        type="button"
                                        onClick={() => createNewKey(device.id)}
                                        className="rounded-lg border border-emerald-200 bg-emerald-50 px-3 py-1.5 text-xs font-medium text-emerald-800 hover:bg-emerald-100"
                                    >
                                        + Generate Key
                                    </button>
                                    <button
                                        type="button"
                                        onClick={() => {
                                            if (window.confirm(`Hapus perangkat ${device.device_id}?`)) {
                                                router.delete(`/devices/${device.id}`);
                                            }
                                        }}
                                        className="rounded-lg border border-rose-200 px-3 py-1.5 text-xs font-medium text-rose-700 hover:bg-rose-50"
                                    >
                                        Hapus
                                    </button>
                                </div>
                            </div>

                            {/* API Keys */}
                            <div className="mt-4 border-t border-slate-100 pt-3">
                                <p className="mb-2 text-xs font-semibold uppercase tracking-wide text-slate-500">
                                    API Keys ({api_keys.length})
                                </p>
                                <div className="space-y-1.5">
                                    {api_keys.map((key) => (
                                        <div
                                            key={key.id}
                                            className="flex flex-wrap items-center justify-between gap-2 rounded-lg bg-slate-50 px-3 py-2 text-xs"
                                        >
                                            <div>
                                                <span className="font-medium text-slate-800">{key.name}</span>{' '}
                                                <code className="ml-1 text-slate-500">{key.key_prefix}••••••••</code>
                                            </div>
                                            <div className="flex items-center gap-3">
                                                {key.revoked_at ? (
                                                    <span className="rounded-full bg-rose-100 px-2 py-0.5 text-[11px] font-medium text-rose-700">
                                                        Dicabut
                                                    </span>
                                                ) : (
                                                    <button
                                                        type="button"
                                                        onClick={() => router.delete(`/device-keys/${key.id}`)}
                                                        className="text-rose-600 hover:underline"
                                                    >
                                                        Cabut Key
                                                    </button>
                                                )}
                                            </div>
                                        </div>
                                    ))}
                                </div>
                            </div>
                        </div>
                    ))}
                </section>

                {/* Register New Device */}
                <section className="h-fit rounded-2xl border border-slate-200 bg-white p-6 shadow-xs">
                    <h2 className="text-base font-semibold text-slate-900">Daftarkan Perangkat Baru</h2>
                    <form onSubmit={submitDevice} className="mt-4 space-y-3.5">
                        <div>
                            <label className="block text-xs font-medium text-slate-600">Device ID</label>
                            <input
                                type="text"
                                required
                                placeholder="ESP32-CAM-002"
                                value={createForm.data.device_id}
                                onChange={(e) => createForm.setData('device_id', e.target.value)}
                                className="mt-1 w-full rounded-lg border border-slate-300 px-3 py-2 text-sm"
                            />
                            {createForm.errors.device_id && (
                                <p className="mt-1 text-xs text-rose-600">{createForm.errors.device_id}</p>
                            )}
                        </div>
                        <div>
                            <label className="block text-xs font-medium text-slate-600">Nama Perangkat</label>
                            <input
                                type="text"
                                required
                                placeholder="Kamera Pintu Utama"
                                value={createForm.data.name}
                                onChange={(e) => createForm.setData('name', e.target.value)}
                                className="mt-1 w-full rounded-lg border border-slate-300 px-3 py-2 text-sm"
                            />
                        </div>
                        <div>
                            <label className="block text-xs font-medium text-slate-600">Lokasi</label>
                            <input
                                type="text"
                                required
                                placeholder="Gedung A - Lantai 1"
                                value={createForm.data.location}
                                onChange={(e) => createForm.setData('location', e.target.value)}
                                className="mt-1 w-full rounded-lg border border-slate-300 px-3 py-2 text-sm"
                            />
                        </div>
                        <div>
                            <label className="block text-xs font-medium text-slate-600">Versi Firmware</label>
                            <input
                                type="text"
                                value={createForm.data.firmware_version}
                                onChange={(e) => createForm.setData('firmware_version', e.target.value)}
                                className="mt-1 w-full rounded-lg border border-slate-300 px-3 py-2 text-sm"
                            />
                        </div>
                        <button
                            type="submit"
                            disabled={createForm.processing}
                            className="w-full rounded-lg bg-emerald-600 px-4 py-2 text-sm font-semibold text-white hover:bg-emerald-500"
                        >
                            Simpan &amp; Buat API Key
                        </button>
                    </form>
                </section>
            </div>

            {/* Device Logs */}
            <section className="mt-6 rounded-2xl border border-slate-200 bg-white p-6 shadow-xs">
                <h2 className="text-base font-semibold text-slate-900">Log Perangkat Terbaru</h2>
                <div className="mt-4 overflow-x-auto">
                    <table className="min-w-full divide-y divide-slate-200 text-xs">
                        <thead className="bg-slate-50 text-left font-semibold uppercase text-slate-500">
                            <tr>
                                <th className="px-3 py-2.5">Waktu</th>
                                <th className="px-3 py-2.5">Perangkat</th>
                                <th className="px-3 py-2.5">Level</th>
                                <th className="px-3 py-2.5">Event</th>
                                <th className="px-3 py-2.5">Pesan</th>
                                <th className="px-3 py-2.5">IP</th>
                            </tr>
                        </thead>
                        <tbody className="divide-y divide-slate-100">
                            {recent_logs.map((log) => (
                                <tr key={log.id}>
                                    <td className="px-3 py-2 font-mono text-slate-500">
                                        {new Date(log.created_at).toLocaleString('id-ID')}
                                    </td>
                                    <td className="px-3 py-2 font-medium text-slate-800">
                                        {log.device?.device_id ?? `#${log.device_id}`}
                                    </td>
                                    <td className="px-3 py-2 uppercase">{log.level}</td>
                                    <td className="px-3 py-2 font-mono">{log.event_type}</td>
                                    <td className="px-3 py-2 text-slate-700">{log.message}</td>
                                    <td className="px-3 py-2 font-mono text-slate-500">{log.ip_address ?? '-'}</td>
                                </tr>
                            ))}
                        </tbody>
                    </table>
                </div>
            </section>
        </AppLayout>
    );
}
