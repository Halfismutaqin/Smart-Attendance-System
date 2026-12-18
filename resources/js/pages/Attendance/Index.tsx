import { router, useForm } from '@inertiajs/react';
import { useState, type FormEvent } from 'react';

import AppLayout from '@/layouts/AppLayout';
import type { AttendanceRecord, AttendanceStatus, UserRecord } from '@/types';

interface AttendanceIndexProps {
    records: AttendanceRecord[];
    users: UserRecord[];
    today: string;
    can_manual: boolean;
    filters: {
        date_from: string;
        date_to: string;
        status: string | null;
        search: string;
    };
}

const STATUS_STYLE: Record<string, string> = {
    present: 'bg-emerald-100 text-emerald-800',
    late: 'bg-amber-100 text-amber-800',
    absent: 'bg-rose-100 text-rose-800',
    holiday: 'bg-sky-100 text-sky-800',
    leave: 'bg-purple-100 text-purple-800',
};

export default function AttendanceIndex({ records, users, today, can_manual, filters }: AttendanceIndexProps) {
    const [dateFrom, setDateFrom] = useState(filters.date_from);
    const [dateTo, setDateTo] = useState(filters.date_to);
    const [status, setStatus] = useState(filters.status ?? '');
    const [search, setSearch] = useState(filters.search);
    const [proofUrl, setProofUrl] = useState<string | null>(null);
    const [manualOpen, setManualOpen] = useState(false);

    const manualForm = useForm<{
        user_id: number;
        attendance_date: string;
        action_type: 'check_in' | 'check_out' | 'leave';
        status: AttendanceStatus;
        notes: string;
    }>({
        user_id: users[0]?.id ?? 0,
        attendance_date: today,
        action_type: 'check_in',
        status: 'present',
        notes: '',
    });

    function applyFilters(e: FormEvent) {
        e.preventDefault();
        router.get(
            '/attendance',
            { date_from: dateFrom, date_to: dateTo, status: status || undefined, search },
            { preserveState: true, replace: true },
        );
    }

    function submitManual(e: FormEvent) {
        e.preventDefault();
        manualForm.post('/attendance/manual', {
            onSuccess: () => {
                manualForm.reset('notes');
                setManualOpen(false);
            },
        });
    }

    function formatTime(iso: string | null) {
        if (!iso) {
            return '-';
        }
        return new Date(iso).toLocaleTimeString('id-ID', { hour: '2-digit', minute: '2-digit', second: '2-digit' });
    }

    return (
        <AppLayout
            title="Absensi"
            subtitle="Riwayat check-in, check-out, keterlambatan, foto bukti privat, dan absen manual"
            actions={
                <div className="flex items-center gap-2">
                    <a
                        href="/kiosk"
                        target="_blank"
                        rel="noreferrer"
                        className="rounded-lg border border-slate-300 bg-white px-3.5 py-2 text-sm font-medium text-slate-700 hover:bg-slate-50"
                    >
                        Buka Terminal Tablet
                    </a>
                    {can_manual && (
                        <button
                            type="button"
                            onClick={() => setManualOpen(true)}
                            className="rounded-lg bg-emerald-600 px-4 py-2 text-sm font-medium text-white shadow-xs hover:bg-emerald-500"
                        >
                            + Absen Manual
                        </button>
                    )}
                </div>
            }
        >
            <form
                onSubmit={applyFilters}
                className="mb-6 flex flex-wrap items-end gap-3 rounded-2xl border border-slate-200 bg-white p-4 shadow-xs"
            >
                <div>
                    <label className="block text-xs font-medium text-slate-600">Dari Tanggal</label>
                    <input
                        type="date"
                        value={dateFrom}
                        onChange={(e) => setDateFrom(e.target.value)}
                        className="mt-1 rounded-lg border border-slate-300 px-3 py-2 text-sm"
                    />
                </div>
                <div>
                    <label className="block text-xs font-medium text-slate-600">Sampai Tanggal</label>
                    <input
                        type="date"
                        value={dateTo}
                        onChange={(e) => setDateTo(e.target.value)}
                        className="mt-1 rounded-lg border border-slate-300 px-3 py-2 text-sm"
                    />
                </div>
                <div>
                    <label className="block text-xs font-medium text-slate-600">Status</label>
                    <select
                        value={status}
                        onChange={(e) => setStatus(e.target.value)}
                        className="mt-1 rounded-lg border border-slate-300 px-3 py-2 text-sm"
                    >
                        <option value="">Semua Status</option>
                        <option value="present">Hadir</option>
                        <option value="late">Terlambat</option>
                        <option value="absent">Tidak Hadir</option>
                        <option value="leave">Izin / Cuti</option>
                    </select>
                </div>
                <div className="min-w-48 flex-1">
                    <label className="block text-xs font-medium text-slate-600">Pencarian</label>
                    <input
                        type="text"
                        value={search}
                        onChange={(e) => setSearch(e.target.value)}
                        placeholder="Nama, nomor induk, departemen..."
                        className="mt-1 w-full rounded-lg border border-slate-300 px-3 py-2 text-sm"
                    />
                </div>
                <button
                    type="submit"
                    className="rounded-lg bg-slate-900 px-4 py-2 text-sm font-medium text-white hover:bg-slate-800"
                >
                    Terapkan
                </button>
            </form>

            <div className="overflow-hidden rounded-2xl border border-slate-200 bg-white shadow-xs">
                <div className="overflow-x-auto">
                    <table className="min-w-full divide-y divide-slate-200 text-sm">
                        <thead className="bg-slate-50 text-left text-xs font-semibold uppercase tracking-wider text-slate-500">
                            <tr>
                                <th className="px-4 py-3">Tanggal</th>
                                <th className="px-4 py-3">Pengguna</th>
                                <th className="px-4 py-3">Check-In</th>
                                <th className="px-4 py-3">Check-Out</th>
                                <th className="px-4 py-3">Status</th>
                                <th className="px-4 py-3">Perangkat / Catatan</th>
                                <th className="px-4 py-3 text-right">Bukti Foto</th>
                            </tr>
                        </thead>
                        <tbody className="divide-y divide-slate-100">
                            {records.length === 0 ? (
                                <tr>
                                    <td colSpan={7} className="px-4 py-10 text-center text-slate-400">
                                        Belum ada data absensi pada rentang tanggal ini.
                                    </td>
                                </tr>
                            ) : (
                                records.map((row) => (
                                    <tr key={row.id} className="hover:bg-slate-50/60">
                                        <td className="px-4 py-3 font-mono text-xs text-slate-700">
                                            {row.attendance_date}
                                        </td>
                                        <td className="px-4 py-3">
                                            <div className="font-medium text-slate-900">
                                                {row.user?.profile?.full_name ??
                                                    row.user?.name ??
                                                    `User #${row.user_id}`}
                                            </div>
                                            <div className="text-xs text-slate-500">
                                                {row.user?.profile?.employee_number ?? ''} ·{' '}
                                                {row.user?.profile?.department ?? '-'}
                                            </div>
                                        </td>
                                        <td className="px-4 py-3">
                                            <div className="font-mono text-xs text-slate-900">
                                                {formatTime(row.check_in_at)}
                                            </div>
                                            {row.check_in_confidence !== null && (
                                                <div className="text-[11px] text-slate-400">
                                                    Sim {(row.check_in_confidence * 100).toFixed(1)}%
                                                </div>
                                            )}
                                        </td>
                                        <td className="px-4 py-3">
                                            <div className="font-mono text-xs text-slate-900">
                                                {formatTime(row.check_out_at)}
                                            </div>
                                            {row.check_out_confidence !== null && (
                                                <div className="text-[11px] text-slate-400">
                                                    Sim {(row.check_out_confidence * 100).toFixed(1)}%
                                                </div>
                                            )}
                                        </td>
                                        <td className="px-4 py-3">
                                            <span
                                                className={`rounded-full px-2.5 py-0.5 text-xs font-medium ${
                                                    STATUS_STYLE[row.status] ?? 'bg-slate-100 text-slate-700'
                                                }`}
                                            >
                                                {row.status}
                                                {row.late_minutes > 0 ? ` (+${row.late_minutes}m)` : ''}
                                            </span>
                                        </td>
                                        <td className="px-4 py-3 text-xs text-slate-600">
                                            <div>{row.device?.name ?? 'Manual'}</div>
                                            {row.notes && <div className="text-[11px] text-slate-400">{row.notes}</div>}
                                        </td>
                                        <td className="px-4 py-3 text-right">
                                            <div className="inline-flex gap-1.5">
                                                {row.check_in_photo_path && (
                                                    <button
                                                        type="button"
                                                        onClick={() =>
                                                            setProofUrl(`/attendance/${row.id}/photo/check_in`)
                                                        }
                                                        className="rounded-md border border-slate-200 px-2 py-1 text-xs text-slate-700 hover:bg-slate-100"
                                                    >
                                                        Foto In
                                                    </button>
                                                )}
                                                {row.check_out_photo_path && (
                                                    <button
                                                        type="button"
                                                        onClick={() =>
                                                            setProofUrl(`/attendance/${row.id}/photo/check_out`)
                                                        }
                                                        className="rounded-md border border-slate-200 px-2 py-1 text-xs text-slate-700 hover:bg-slate-100"
                                                    >
                                                        Foto Out
                                                    </button>
                                                )}
                                            </div>
                                        </td>
                                    </tr>
                                ))
                            )}
                        </tbody>
                    </table>
                </div>
            </div>

            {/* Manual Attendance Modal */}
            {manualOpen && can_manual && (
                <div
                    className="fixed inset-0 z-50 flex items-center justify-center bg-slate-950/60 p-4"
                    onClick={() => setManualOpen(false)}
                >
                    <div
                        className="w-full max-w-md rounded-2xl bg-white p-6 shadow-2xl"
                        onClick={(e) => e.stopPropagation()}
                    >
                        <div className="mb-4 flex items-center justify-between">
                            <h2 className="text-lg font-semibold text-slate-900">Catat Absen Manual</h2>
                            <button
                                type="button"
                                onClick={() => setManualOpen(false)}
                                className="text-slate-400 hover:text-slate-700"
                            >
                                ✕
                            </button>
                        </div>

                        <form onSubmit={submitManual} className="space-y-4">
                            <div>
                                <label className="block text-xs font-medium text-slate-600">Pengguna</label>
                                <select
                                    value={manualForm.data.user_id}
                                    onChange={(e) => manualForm.setData('user_id', Number(e.target.value))}
                                    className="mt-1 w-full rounded-lg border border-slate-300 px-3 py-2 text-sm"
                                >
                                    {users.map((u) => (
                                        <option key={u.id} value={u.id}>
                                            {u.profile?.employee_number ?? `USR-${u.id}`} —{' '}
                                            {u.profile?.full_name ?? u.name}
                                        </option>
                                    ))}
                                </select>
                            </div>

                            <div className="grid grid-cols-2 gap-3">
                                <div>
                                    <label className="block text-xs font-medium text-slate-600">Tanggal</label>
                                    <input
                                        type="date"
                                        required
                                        value={manualForm.data.attendance_date}
                                        onChange={(e) => manualForm.setData('attendance_date', e.target.value)}
                                        className="mt-1 w-full rounded-lg border border-slate-300 px-3 py-2 text-sm"
                                    />
                                </div>
                                <div>
                                    <label className="block text-xs font-medium text-slate-600">Jenis</label>
                                    <select
                                        value={manualForm.data.action_type}
                                        onChange={(e) =>
                                            manualForm.setData(
                                                'action_type',
                                                e.target.value as 'check_in' | 'check_out' | 'leave',
                                            )
                                        }
                                        className="mt-1 w-full rounded-lg border border-slate-300 px-3 py-2 text-sm"
                                    >
                                        <option value="check_in">Check-In</option>
                                        <option value="check_out">Check-Out</option>
                                        <option value="leave">Izin / Cuti</option>
                                    </select>
                                </div>
                            </div>

                            {manualForm.data.action_type === 'check_in' && (
                                <div>
                                    <label className="block text-xs font-medium text-slate-600">Status</label>
                                    <select
                                        value={manualForm.data.status}
                                        onChange={(e) =>
                                            manualForm.setData('status', e.target.value as AttendanceStatus)
                                        }
                                        className="mt-1 w-full rounded-lg border border-slate-300 px-3 py-2 text-sm"
                                    >
                                        <option value="present">Hadir (Tepat Waktu)</option>
                                        <option value="late">Terlambat</option>
                                    </select>
                                </div>
                            )}

                            <div>
                                <label className="block text-xs font-medium text-slate-600">Catatan</label>
                                <input
                                    type="text"
                                    placeholder="Opsional: alasan absen manual"
                                    value={manualForm.data.notes}
                                    onChange={(e) => manualForm.setData('notes', e.target.value)}
                                    className="mt-1 w-full rounded-lg border border-slate-300 px-3 py-2 text-sm"
                                />
                            </div>

                            <div className="flex justify-end gap-2 pt-2">
                                <button
                                    type="button"
                                    onClick={() => setManualOpen(false)}
                                    className="rounded-lg border border-slate-300 px-4 py-2 text-sm font-medium text-slate-700"
                                >
                                    Batal
                                </button>
                                <button
                                    type="submit"
                                    disabled={manualForm.processing || users.length === 0}
                                    className="rounded-lg bg-emerald-600 px-4 py-2 text-sm font-semibold text-white hover:bg-emerald-500 disabled:opacity-50"
                                >
                                    {manualForm.processing ? 'Menyimpan...' : 'Simpan'}
                                </button>
                            </div>
                        </form>
                    </div>
                </div>
            )}

            {proofUrl && (
                <div
                    className="fixed inset-0 z-50 flex items-center justify-center bg-slate-950/75 p-4"
                    onClick={() => setProofUrl(null)}
                >
                    <div
                        className="max-w-md overflow-hidden rounded-2xl bg-white p-4 shadow-2xl"
                        onClick={(e) => e.stopPropagation()}
                    >
                        <div className="mb-3 flex items-center justify-between">
                            <h3 className="text-sm font-semibold text-slate-900">Foto Bukti Absensi (Privat)</h3>
                            <button
                                type="button"
                                onClick={() => setProofUrl(null)}
                                className="text-slate-400 hover:text-slate-700"
                            >
                                ✕
                            </button>
                        </div>
                        <img src={proofUrl} alt="Bukti Absensi" className="w-full rounded-xl object-contain" />
                    </div>
                </div>
            )}
        </AppLayout>
    );
}
