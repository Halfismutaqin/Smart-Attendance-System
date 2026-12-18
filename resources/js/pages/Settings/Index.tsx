import { useForm } from '@inertiajs/react';
import type { FormEvent } from 'react';

import AppLayout from '@/layouts/AppLayout';
import type { SettingRecord } from '@/types';

interface SettingsIndexProps {
    settings: SettingRecord[];
}

export default function SettingsIndex({ settings }: SettingsIndexProps) {
    function findValue(key: string, fallback: string): string {
        return settings.find((s) => s.key === key)?.value ?? fallback;
    }

    const form = useForm({
        face_similarity_threshold: Number(findValue('face_similarity_threshold', '0.40')),
        face_detection_threshold: Number(findValue('face_detection_threshold', '0.65')),
        face_model_version: findValue('face_model_version', 'yunet_2023mar+sface_2021dec:v1'),
        reject_multiple_faces: findValue('reject_multiple_faces', 'true') === 'true',
        liveness_check_enabled: findValue('liveness_check_enabled', 'true') === 'true',
        liveness_min_sharpness: Number(findValue('liveness_min_sharpness', '15.0')),
        duplicate_cooldown_seconds: Number(findValue('duplicate_cooldown_seconds', '300')),
        device_replay_window_seconds: Number(findValue('device_replay_window_seconds', '300')),
        device_offline_after_seconds: Number(findValue('device_offline_after_seconds', '180')),
        attendance_timezone: findValue('attendance_timezone', 'Asia/Jakarta'),
    });

    function handleSubmit(e: FormEvent) {
        e.preventDefault();
        form.put('/settings');
    }

    return (
        <AppLayout
            title="Pengaturan Sistem"
            subtitle="Konfigurasi ambang kemiripan wajah, versi model ONNX, keamanan, dan zona waktu"
        >
            <form onSubmit={handleSubmit} className="max-w-3xl space-y-6">
                <section className="rounded-2xl border border-slate-200 bg-white p-6 shadow-xs">
                    <h2 className="text-base font-semibold text-slate-900">Face Recognition (ONNX)</h2>
                    <div className="mt-4 grid grid-cols-1 gap-4 sm:grid-cols-2">
                        <div>
                            <label className="block text-xs font-medium text-slate-600">
                                Ambang Cosine Similarity (0.10 – 0.99)
                            </label>
                            <input
                                type="number"
                                step="0.01"
                                min="0.1"
                                max="0.99"
                                value={form.data.face_similarity_threshold}
                                onChange={(e) => form.setData('face_similarity_threshold', Number(e.target.value))}
                                className="mt-1 w-full rounded-lg border border-slate-300 px-3 py-2 text-sm"
                            />
                        </div>
                        <div>
                            <label className="block text-xs font-medium text-slate-600">
                                Ambang Deteksi Wajah (0.10 – 0.99)
                            </label>
                            <input
                                type="number"
                                step="0.01"
                                min="0.1"
                                max="0.99"
                                value={form.data.face_detection_threshold}
                                onChange={(e) => form.setData('face_detection_threshold', Number(e.target.value))}
                                className="mt-1 w-full rounded-lg border border-slate-300 px-3 py-2 text-sm"
                            />
                        </div>
                        <div className="sm:col-span-2">
                            <label className="block text-xs font-medium text-slate-600">Versi Model Aktif</label>
                            <input
                                type="text"
                                value={form.data.face_model_version}
                                onChange={(e) => form.setData('face_model_version', e.target.value)}
                                className="mt-1 w-full rounded-lg border border-slate-300 px-3 py-2 font-mono text-sm"
                            />
                        </div>
                        <label className="flex items-center gap-2 text-sm text-slate-700 sm:col-span-2">
                            <input
                                type="checkbox"
                                checked={form.data.reject_multiple_faces}
                                onChange={(e) => form.setData('reject_multiple_faces', e.target.checked)}
                                className="h-4 w-4 rounded border-slate-300 text-emerald-600"
                            />
                            Tolak otomatis apabila terdeteksi lebih dari satu wajah
                        </label>
                    </div>
                </section>

                <section className="rounded-2xl border border-slate-200 bg-white p-6 shadow-xs">
                    <h2 className="text-base font-semibold text-slate-900">Keamanan &amp; Operasional</h2>
                    <div className="mt-4 grid grid-cols-1 gap-4 sm:grid-cols-2">
                        <div>
                            <label className="block text-xs font-medium text-slate-600">
                                Minimum Sharpness (Passive Liveness)
                            </label>
                            <input
                                type="number"
                                step="0.5"
                                min="0"
                                max="500"
                                value={form.data.liveness_min_sharpness}
                                onChange={(e) => form.setData('liveness_min_sharpness', Number(e.target.value))}
                                className="mt-1 w-full rounded-lg border border-slate-300 px-3 py-2 text-sm"
                            />
                        </div>
                        <div>
                            <label className="block text-xs font-medium text-slate-600">
                                Cooldown Anti-Duplikat (detik)
                            </label>
                            <input
                                type="number"
                                min="0"
                                max="7200"
                                value={form.data.duplicate_cooldown_seconds}
                                onChange={(e) => form.setData('duplicate_cooldown_seconds', Number(e.target.value))}
                                className="mt-1 w-full rounded-lg border border-slate-300 px-3 py-2 text-sm"
                            />
                        </div>
                        <div>
                            <label className="block text-xs font-medium text-slate-600">
                                Replay Protection Window (detik)
                            </label>
                            <input
                                type="number"
                                min="30"
                                max="3600"
                                value={form.data.device_replay_window_seconds}
                                onChange={(e) => form.setData('device_replay_window_seconds', Number(e.target.value))}
                                className="mt-1 w-full rounded-lg border border-slate-300 px-3 py-2 text-sm"
                            />
                        </div>
                        <div>
                            <label className="block text-xs font-medium text-slate-600">
                                Timeout Perangkat Offline (detik)
                            </label>
                            <input
                                type="number"
                                min="30"
                                max="86400"
                                value={form.data.device_offline_after_seconds}
                                onChange={(e) => form.setData('device_offline_after_seconds', Number(e.target.value))}
                                className="mt-1 w-full rounded-lg border border-slate-300 px-3 py-2 text-sm"
                            />
                        </div>
                        <div className="sm:col-span-2">
                            <label className="block text-xs font-medium text-slate-600">
                                Zona Waktu Absensi (IANA)
                            </label>
                            <input
                                type="text"
                                value={form.data.attendance_timezone}
                                onChange={(e) => form.setData('attendance_timezone', e.target.value)}
                                className="mt-1 w-full rounded-lg border border-slate-300 px-3 py-2 font-mono text-sm"
                            />
                        </div>
                        <label className="flex items-center gap-2 text-sm text-slate-700 sm:col-span-2">
                            <input
                                type="checkbox"
                                checked={form.data.liveness_check_enabled}
                                onChange={(e) => form.setData('liveness_check_enabled', e.target.checked)}
                                className="h-4 w-4 rounded border-slate-300 text-emerald-600"
                            />
                            Aktifkan pemeriksaan liveness / kualitas citra pasif
                        </label>
                    </div>
                </section>

                <div className="flex justify-end">
                    <button
                        type="submit"
                        disabled={form.processing}
                        className="rounded-lg bg-emerald-600 px-6 py-2.5 text-sm font-semibold text-white shadow-xs hover:bg-emerald-500 disabled:opacity-50"
                    >
                        {form.processing ? 'Menyimpan...' : 'Simpan Pengaturan'}
                    </button>
                </div>
            </form>
        </AppLayout>
    );
}
