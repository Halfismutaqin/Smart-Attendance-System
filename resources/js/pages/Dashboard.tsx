import AppLayout from '@/layouts/AppLayout';
import type { AttendanceLogRecord } from '@/types';

interface DashboardStats {
    total_users: number;
    today_present: number;
    today_late: number;
    today_absent: number;
    active_devices: number;
    total_devices: number;
    today: string;
}

interface DailyTrendPoint {
    date: string;
    present: number;
    late: number;
    absent: number;
}

interface DashboardProps {
    stats: DashboardStats;
    chart: DailyTrendPoint[];
    recent_activity: AttendanceLogRecord[];
}

const EVENT_BADGE: Record<string, string> = {
    check_in: 'bg-emerald-100 text-emerald-800',
    check_out: 'bg-sky-100 text-sky-800',
    duplicate_blocked: 'bg-amber-100 text-amber-800',
    unknown_face: 'bg-rose-100 text-rose-800',
    no_face: 'bg-slate-100 text-slate-700',
    multiple_faces: 'bg-amber-100 text-amber-800',
    schedule_rejected: 'bg-orange-100 text-orange-800',
    liveness_failed: 'bg-rose-100 text-rose-800',
    error: 'bg-rose-100 text-rose-800',
};

export default function Dashboard({ stats, chart, recent_activity }: DashboardProps) {
    const maxBarTotal = Math.max(1, ...chart.map((point) => point.present + point.late + point.absent));

    const kpis = [
        {
            label: 'Total Pengguna',
            value: stats.total_users,
            hint: 'Pengguna aktif terdaftar',
            accent: 'border-slate-200 bg-white text-slate-900',
        },
        {
            label: 'Hadir Hari Ini',
            value: stats.today_present,
            hint: `Tanggal ${stats.today}`,
            accent: 'border-emerald-200 bg-emerald-50/70 text-emerald-900',
        },
        {
            label: 'Terlambat',
            value: stats.today_late,
            hint: 'Melewati toleransi jadwal',
            accent: 'border-amber-200 bg-amber-50/70 text-amber-900',
        },
        {
            label: 'Tidak Hadir',
            value: stats.today_absent,
            hint: 'Belum tercatat hari ini',
            accent: 'border-rose-200 bg-rose-50/70 text-rose-900',
        },
        {
            label: 'Perangkat Aktif',
            value: `${stats.active_devices}/${stats.total_devices}`,
            hint: 'ESP32-CAM online',
            accent: 'border-sky-200 bg-sky-50/70 text-sky-900',
        },
    ];

    return (
        <AppLayout title="Dashboard" subtitle={`Ringkasan absensi real-time · ${stats.today}`}>
            <div className="grid grid-cols-1 gap-4 sm:grid-cols-2 xl:grid-cols-5">
                {kpis.map((kpi) => (
                    <div key={kpi.label} className={`rounded-2xl border p-5 shadow-xs ${kpi.accent}`}>
                        <p className="text-xs font-medium uppercase tracking-wide opacity-75">{kpi.label}</p>
                        <p className="mt-2 text-3xl font-bold tracking-tight">{kpi.value}</p>
                        <p className="mt-1 text-xs opacity-70">{kpi.hint}</p>
                    </div>
                ))}
            </div>

            <div className="mt-6 grid grid-cols-1 gap-6 xl:grid-cols-3">
                {/* 7-Day Attendance Chart */}
                <section className="rounded-2xl border border-slate-200 bg-white p-6 shadow-xs xl:col-span-2">
                    <div className="flex flex-wrap items-center justify-between gap-2">
                        <div>
                            <h2 className="text-base font-semibold text-slate-900">Grafik Absensi 7 Hari Terakhir</h2>
                            <p className="text-xs text-slate-500">Perbandingan hadir, terlambat, dan tidak hadir</p>
                        </div>
                        <div className="flex items-center gap-4 text-xs text-slate-600">
                            <span className="flex items-center gap-1.5">
                                <span className="h-2.5 w-2.5 rounded-full bg-emerald-500" /> Hadir
                            </span>
                            <span className="flex items-center gap-1.5">
                                <span className="h-2.5 w-2.5 rounded-full bg-amber-400" /> Terlambat
                            </span>
                            <span className="flex items-center gap-1.5">
                                <span className="h-2.5 w-2.5 rounded-full bg-slate-200" /> Tidak Hadir
                            </span>
                        </div>
                    </div>

                    <div className="mt-6 grid h-56 grid-cols-7 items-end gap-3">
                        {chart.map((point) => {
                            const presentPct = (point.present / maxBarTotal) * 100;
                            const latePct = (point.late / maxBarTotal) * 100;
                            const absentPct = (point.absent / maxBarTotal) * 100;
                            return (
                                <div key={point.date} className="flex h-full flex-col items-center justify-end gap-2">
                                    <div className="flex h-44 w-full max-w-12 flex-col-reverse overflow-hidden rounded-lg bg-slate-100">
                                        <div
                                            style={{ height: `${presentPct}%` }}
                                            className="w-full bg-emerald-500 transition-all"
                                            title={`Hadir: ${point.present}`}
                                        />
                                        <div
                                            style={{ height: `${latePct}%` }}
                                            className="w-full bg-amber-400 transition-all"
                                            title={`Terlambat: ${point.late}`}
                                        />
                                        <div
                                            style={{ height: `${absentPct}%` }}
                                            className="w-full bg-slate-200 transition-all"
                                            title={`Tidak Hadir: ${point.absent}`}
                                        />
                                    </div>
                                    <div className="text-center">
                                        <div className="text-[11px] font-medium text-slate-700">
                                            {point.date.slice(5)}
                                        </div>
                                        <div className="text-[10px] text-slate-400">{point.present + point.late}</div>
                                    </div>
                                </div>
                            );
                        })}
                    </div>
                </section>

                {/* Recent Activity */}
                <section className="rounded-2xl border border-slate-200 bg-white p-6 shadow-xs">
                    <h2 className="text-base font-semibold text-slate-900">Aktivitas Terbaru</h2>
                    <p className="text-xs text-slate-500">Log pemindaian wajah &amp; perangkat terkini</p>

                    <div className="mt-4 divide-y divide-slate-100">
                        {recent_activity.length === 0 ? (
                            <p className="py-8 text-center text-sm text-slate-400">Belum ada aktivitas absensi.</p>
                        ) : (
                            recent_activity.map((item) => (
                                <div key={item.id} className="flex items-start justify-between gap-3 py-3">
                                    <div className="min-w-0">
                                        <p className="truncate text-sm font-medium text-slate-900">
                                            {item.user?.name ?? 'Wajah Tidak Dikenal'}
                                        </p>
                                        <p className="truncate text-xs text-slate-500">{item.message}</p>
                                        <p className="mt-0.5 text-[11px] text-slate-400">
                                            {item.device?.name ?? 'Perangkat'} ·{' '}
                                            {new Date(item.captured_at).toLocaleString('id-ID')}
                                        </p>
                                    </div>
                                    <span
                                        className={`shrink-0 rounded-full px-2 py-0.5 text-[11px] font-medium ${
                                            EVENT_BADGE[item.event_type] ?? 'bg-slate-100 text-slate-700'
                                        }`}
                                    >
                                        {item.event_type}
                                    </span>
                                </div>
                            ))
                        )}
                    </div>
                </section>
            </div>
        </AppLayout>
    );
}
