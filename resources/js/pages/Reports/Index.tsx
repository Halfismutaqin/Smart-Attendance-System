import { router } from '@inertiajs/react';
import { useState, type FormEvent } from 'react';

import AppLayout from '@/layouts/AppLayout';

interface UserRecap {
    user_id: number;
    employee_number: string;
    full_name: string;
    department: string;
    position: string;
    present_days: number;
    late_days: number;
    absent_days: number;
    total_late_minutes: number;
}

interface ReportsIndexProps {
    recaps: UserRecap[];
    filters: {
        period: string;
        date: string;
        month: string;
        department: string;
        start: string;
        end: string;
    };
}

export default function ReportsIndex({ recaps, filters }: ReportsIndexProps) {
    const [period, setPeriod] = useState(filters.period);
    const [date, setDate] = useState(filters.date);
    const [month, setMonth] = useState(filters.month);
    const [department, setDepartment] = useState(filters.department);

    function applyFilter(e: FormEvent) {
        e.preventDefault();
        router.get('/reports', { period, date, month, department }, { preserveState: true, replace: true });
    }

    const exportParams = new URLSearchParams({
        period,
        date,
        month,
        department,
    }).toString();

    return (
        <AppLayout
            title="Laporan Absensi"
            subtitle={`Rekap ${filters.period === 'daily' ? 'harian' : 'bulanan'}: ${filters.start} s/d ${filters.end}`}
            actions={
                <a
                    href={`/reports/export?${exportParams}`}
                    className="rounded-lg bg-emerald-600 px-4 py-2 text-sm font-medium text-white shadow-xs hover:bg-emerald-500"
                >
                    Export CSV
                </a>
            }
        >
            <form
                onSubmit={applyFilter}
                className="mb-6 flex flex-wrap items-end gap-3 rounded-2xl border border-slate-200 bg-white p-4 shadow-xs"
            >
                <div>
                    <label className="block text-xs font-medium text-slate-600">Periode</label>
                    <select
                        value={period}
                        onChange={(e) => setPeriod(e.target.value)}
                        className="mt-1 rounded-lg border border-slate-300 px-3 py-2 text-sm"
                    >
                        <option value="monthly">Bulanan</option>
                        <option value="daily">Harian</option>
                    </select>
                </div>

                {period === 'daily' ? (
                    <div>
                        <label className="block text-xs font-medium text-slate-600">Tanggal</label>
                        <input
                            type="date"
                            value={date}
                            onChange={(e) => setDate(e.target.value)}
                            className="mt-1 rounded-lg border border-slate-300 px-3 py-2 text-sm"
                        />
                    </div>
                ) : (
                    <div>
                        <label className="block text-xs font-medium text-slate-600">Bulan</label>
                        <input
                            type="month"
                            value={month}
                            onChange={(e) => setMonth(e.target.value)}
                            className="mt-1 rounded-lg border border-slate-300 px-3 py-2 text-sm"
                        />
                    </div>
                )}

                <div className="min-w-48 flex-1">
                    <label className="block text-xs font-medium text-slate-600">Departemen / Kelas</label>
                    <input
                        type="text"
                        placeholder="Semua departemen"
                        value={department}
                        onChange={(e) => setDepartment(e.target.value)}
                        className="mt-1 w-full rounded-lg border border-slate-300 px-3 py-2 text-sm"
                    />
                </div>

                <button
                    type="submit"
                    className="rounded-lg bg-slate-900 px-4 py-2 text-sm font-medium text-white hover:bg-slate-800"
                >
                    Tampilkan
                </button>
            </form>

            <div className="overflow-hidden rounded-2xl border border-slate-200 bg-white shadow-xs">
                <div className="overflow-x-auto">
                    <table className="min-w-full divide-y divide-slate-200 text-sm">
                        <thead className="bg-slate-50 text-left text-xs font-semibold uppercase tracking-wider text-slate-500">
                            <tr>
                                <th className="px-4 py-3">Nomor Induk</th>
                                <th className="px-4 py-3">Nama Lengkap</th>
                                <th className="px-4 py-3">Departemen / Jabatan</th>
                                <th className="px-4 py-3 text-right">Hadir</th>
                                <th className="px-4 py-3 text-right">Terlambat</th>
                                <th className="px-4 py-3 text-right">Tidak Hadir</th>
                                <th className="px-4 py-3 text-right">Total Telat (m)</th>
                            </tr>
                        </thead>
                        <tbody className="divide-y divide-slate-100">
                            {recaps.map((row) => (
                                <tr key={row.user_id} className="hover:bg-slate-50/60">
                                    <td className="px-4 py-3 font-mono text-xs text-slate-700">
                                        {row.employee_number}
                                    </td>
                                    <td className="px-4 py-3 font-medium text-slate-900">{row.full_name}</td>
                                    <td className="px-4 py-3 text-xs text-slate-600">
                                        {row.department} · {row.position}
                                    </td>
                                    <td className="px-4 py-3 text-right font-semibold text-emerald-700">
                                        {row.present_days}
                                    </td>
                                    <td className="px-4 py-3 text-right font-semibold text-amber-700">
                                        {row.late_days}
                                    </td>
                                    <td className="px-4 py-3 text-right font-semibold text-rose-700">
                                        {row.absent_days}
                                    </td>
                                    <td className="px-4 py-3 text-right font-mono text-xs text-slate-700">
                                        {row.total_late_minutes}
                                    </td>
                                </tr>
                            ))}
                        </tbody>
                    </table>
                </div>
            </div>
        </AppLayout>
    );
}
