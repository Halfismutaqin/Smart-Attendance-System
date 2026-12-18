import { router, useForm } from '@inertiajs/react';
import { type FormEvent } from 'react';

import AppLayout from '@/layouts/AppLayout';
import type { HolidayRecord, ScheduleAssignmentRecord, ScheduleRecord, UserRecord } from '@/types';

interface SchedulesIndexProps {
    schedules: ScheduleRecord[];
    assignments: ScheduleAssignmentRecord[];
    holidays: HolidayRecord[];
    users: UserRecord[];
}

const WEEKDAYS = [
    { label: 'Sen', bit: 1 },
    { label: 'Sel', bit: 2 },
    { label: 'Rab', bit: 4 },
    { label: 'Kam', bit: 8 },
    { label: 'Jum', bit: 16 },
    { label: 'Sab', bit: 32 },
    { label: 'Min', bit: 64 },
];

export default function SchedulesIndex({ schedules, assignments, holidays, users }: SchedulesIndexProps) {
    const scheduleForm = useForm({
        code: '',
        name: '',
        work_days: 31,
        check_in_start: '06:00:00',
        check_in_time: '08:00:00',
        late_tolerance_minutes: 15,
        check_out_start: '16:00:00',
        check_out_time: '17:00:00',
        check_out_end: '22:00:00',
        duplicate_cooldown_seconds: 300,
        is_default: false,
        is_active: true,
    });

    const assignForm = useForm({
        user_id: users[0]?.id ?? 0,
        schedule_id: schedules[0]?.id ?? 0,
        effective_from: new Date().toISOString().slice(0, 10),
        effective_to: '',
    });

    const holidayForm = useForm({
        holiday_date: new Date().toISOString().slice(0, 10),
        name: '',
        description: '',
        is_national: true,
    });

    function toggleWorkDay(bit: number) {
        scheduleForm.setData('work_days', scheduleForm.data.work_days ^ bit);
    }

    function submitSchedule(e: FormEvent) {
        e.preventDefault();
        scheduleForm.post('/schedules', {
            onSuccess: () => scheduleForm.reset('code', 'name'),
        });
    }

    function submitAssignment(e: FormEvent) {
        e.preventDefault();
        assignForm.post('/schedule-assignments');
    }

    function submitHoliday(e: FormEvent) {
        e.preventDefault();
        holidayForm.post('/holidays', {
            onSuccess: () => holidayForm.reset('name', 'description'),
        });
    }

    return (
        <AppLayout
            title="Jadwal & Hari Libur"
            subtitle="Atur jam kerja, toleransi keterlambatan, penugasan, dan hari libur"
        >
            <div className="grid grid-cols-1 gap-6 xl:grid-cols-3">
                {/* Schedules List & Create */}
                <section className="rounded-2xl border border-slate-200 bg-white p-6 shadow-xs xl:col-span-2">
                    <h2 className="text-base font-semibold text-slate-900">Daftar Jadwal Absensi</h2>
                    <div className="mt-4 overflow-x-auto">
                        <table className="min-w-full divide-y divide-slate-200 text-sm">
                            <thead className="bg-slate-50 text-left text-xs font-semibold uppercase text-slate-500">
                                <tr>
                                    <th className="px-3 py-2.5">Kode / Nama</th>
                                    <th className="px-3 py-2.5">Check-In</th>
                                    <th className="px-3 py-2.5">Check-Out</th>
                                    <th className="px-3 py-2.5">Toleransi</th>
                                    <th className="px-3 py-2.5">Hari Kerja</th>
                                    <th className="px-3 py-2.5 text-right">Aksi</th>
                                </tr>
                            </thead>
                            <tbody className="divide-y divide-slate-100">
                                {schedules.map((sch) => (
                                    <tr key={sch.id}>
                                        <td className="px-3 py-2.5">
                                            <div className="font-medium text-slate-900">
                                                {sch.name}{' '}
                                                {sch.is_default && (
                                                    <span className="ml-1 rounded-full bg-emerald-100 px-2 py-0.5 text-[10px] font-semibold text-emerald-800">
                                                        DEFAULT
                                                    </span>
                                                )}
                                            </div>
                                            <div className="font-mono text-xs text-slate-500">{sch.code}</div>
                                        </td>
                                        <td className="px-3 py-2.5 font-mono text-xs">
                                            {sch.check_in_start.slice(0, 5)} – {sch.check_in_time.slice(0, 5)}
                                        </td>
                                        <td className="px-3 py-2.5 font-mono text-xs">
                                            {sch.check_out_start.slice(0, 5)} – {sch.check_out_end.slice(0, 5)}
                                        </td>
                                        <td className="px-3 py-2.5 text-xs">{sch.late_tolerance_minutes} menit</td>
                                        <td className="px-3 py-2.5 text-xs text-slate-600">
                                            {WEEKDAYS.filter((d) => (sch.work_days & d.bit) !== 0)
                                                .map((d) => d.label)
                                                .join(', ')}
                                        </td>
                                        <td className="px-3 py-2.5 text-right">
                                            <button
                                                type="button"
                                                onClick={() => {
                                                    if (window.confirm(`Hapus jadwal ${sch.name}?`)) {
                                                        router.delete(`/schedules/${sch.id}`);
                                                    }
                                                }}
                                                className="rounded-md border border-rose-200 px-2.5 py-1 text-xs text-rose-700 hover:bg-rose-50"
                                            >
                                                Hapus
                                            </button>
                                        </td>
                                    </tr>
                                ))}
                            </tbody>
                        </table>
                    </div>

                    <form onSubmit={submitSchedule} className="mt-6 space-y-4 border-t border-slate-100 pt-5">
                        <h3 className="text-sm font-semibold text-slate-800">Tambah Jadwal Baru</h3>
                        <div className="grid grid-cols-1 gap-3 sm:grid-cols-2">
                            <div>
                                <label className="block text-xs font-medium text-slate-600">Kode Jadwal</label>
                                <input
                                    type="text"
                                    required
                                    placeholder="SHIFT-PAGI"
                                    value={scheduleForm.data.code}
                                    onChange={(e) => scheduleForm.setData('code', e.target.value)}
                                    className="mt-1 w-full rounded-lg border border-slate-300 px-3 py-2 text-sm"
                                />
                                {scheduleForm.errors.code && (
                                    <p className="mt-1 text-xs text-rose-600">{scheduleForm.errors.code}</p>
                                )}
                            </div>
                            <div>
                                <label className="block text-xs font-medium text-slate-600">Nama Jadwal</label>
                                <input
                                    type="text"
                                    required
                                    placeholder="Shift Pagi"
                                    value={scheduleForm.data.name}
                                    onChange={(e) => scheduleForm.setData('name', e.target.value)}
                                    className="mt-1 w-full rounded-lg border border-slate-300 px-3 py-2 text-sm"
                                />
                            </div>
                        </div>

                        <div className="grid grid-cols-2 gap-3 sm:grid-cols-3">
                            <div>
                                <label className="block text-xs font-medium text-slate-600">Mulai Check-In</label>
                                <input
                                    type="time"
                                    step={1}
                                    value={scheduleForm.data.check_in_start}
                                    onChange={(e) => scheduleForm.setData('check_in_start', e.target.value)}
                                    className="mt-1 w-full rounded-lg border border-slate-300 px-3 py-1.5 text-sm"
                                />
                            </div>
                            <div>
                                <label className="block text-xs font-medium text-slate-600">Jam Masuk</label>
                                <input
                                    type="time"
                                    step={1}
                                    value={scheduleForm.data.check_in_time}
                                    onChange={(e) => scheduleForm.setData('check_in_time', e.target.value)}
                                    className="mt-1 w-full rounded-lg border border-slate-300 px-3 py-1.5 text-sm"
                                />
                            </div>
                            <div>
                                <label className="block text-xs font-medium text-slate-600">Toleransi (menit)</label>
                                <input
                                    type="number"
                                    min={0}
                                    max={240}
                                    value={scheduleForm.data.late_tolerance_minutes}
                                    onChange={(e) =>
                                        scheduleForm.setData('late_tolerance_minutes', Number(e.target.value))
                                    }
                                    className="mt-1 w-full rounded-lg border border-slate-300 px-3 py-1.5 text-sm"
                                />
                            </div>
                            <div>
                                <label className="block text-xs font-medium text-slate-600">Mulai Check-Out</label>
                                <input
                                    type="time"
                                    step={1}
                                    value={scheduleForm.data.check_out_start}
                                    onChange={(e) => scheduleForm.setData('check_out_start', e.target.value)}
                                    className="mt-1 w-full rounded-lg border border-slate-300 px-3 py-1.5 text-sm"
                                />
                            </div>
                            <div>
                                <label className="block text-xs font-medium text-slate-600">Jam Pulang</label>
                                <input
                                    type="time"
                                    step={1}
                                    value={scheduleForm.data.check_out_time}
                                    onChange={(e) => scheduleForm.setData('check_out_time', e.target.value)}
                                    className="mt-1 w-full rounded-lg border border-slate-300 px-3 py-1.5 text-sm"
                                />
                            </div>
                            <div>
                                <label className="block text-xs font-medium text-slate-600">Batas Check-Out</label>
                                <input
                                    type="time"
                                    step={1}
                                    value={scheduleForm.data.check_out_end}
                                    onChange={(e) => scheduleForm.setData('check_out_end', e.target.value)}
                                    className="mt-1 w-full rounded-lg border border-slate-300 px-3 py-1.5 text-sm"
                                />
                            </div>
                        </div>

                        <div>
                            <span className="block text-xs font-medium text-slate-600">Hari Kerja</span>
                            <div className="mt-1.5 flex flex-wrap gap-2">
                                {WEEKDAYS.map((day) => {
                                    const checked = (scheduleForm.data.work_days & day.bit) !== 0;
                                    return (
                                        <button
                                            key={day.bit}
                                            type="button"
                                            onClick={() => toggleWorkDay(day.bit)}
                                            className={`rounded-lg px-3 py-1 text-xs font-medium transition ${
                                                checked
                                                    ? 'bg-emerald-600 text-white'
                                                    : 'border border-slate-300 bg-white text-slate-600'
                                            }`}
                                        >
                                            {day.label}
                                        </button>
                                    );
                                })}
                            </div>
                        </div>

                        <div className="flex items-center justify-between pt-1">
                            <label className="flex items-center gap-2 text-sm text-slate-700">
                                <input
                                    type="checkbox"
                                    checked={scheduleForm.data.is_default}
                                    onChange={(e) => scheduleForm.setData('is_default', e.target.checked)}
                                    className="h-4 w-4 rounded border-slate-300 text-emerald-600"
                                />
                                Jadikan jadwal default
                            </label>
                            <button
                                type="submit"
                                disabled={scheduleForm.processing}
                                className="rounded-lg bg-emerald-600 px-4 py-2 text-sm font-medium text-white hover:bg-emerald-500"
                            >
                                Simpan Jadwal
                            </button>
                        </div>
                    </form>
                </section>

                {/* Right Column: Assignments + Holidays */}
                <div className="space-y-6">
                    <section className="rounded-2xl border border-slate-200 bg-white p-6 shadow-xs">
                        <h2 className="text-base font-semibold text-slate-900">Penugasan Jadwal</h2>
                        <form onSubmit={submitAssignment} className="mt-4 space-y-3">
                            <select
                                value={assignForm.data.user_id}
                                onChange={(e) => assignForm.setData('user_id', Number(e.target.value))}
                                className="w-full rounded-lg border border-slate-300 px-3 py-2 text-sm"
                            >
                                {users.map((u) => (
                                    <option key={u.id} value={u.id}>
                                        {u.profile?.full_name ?? u.name}
                                    </option>
                                ))}
                            </select>
                            <select
                                value={assignForm.data.schedule_id}
                                onChange={(e) => assignForm.setData('schedule_id', Number(e.target.value))}
                                className="w-full rounded-lg border border-slate-300 px-3 py-2 text-sm"
                            >
                                {schedules.map((s) => (
                                    <option key={s.id} value={s.id}>
                                        {s.code} — {s.name}
                                    </option>
                                ))}
                            </select>
                            <div className="grid grid-cols-2 gap-2">
                                <input
                                    type="date"
                                    required
                                    value={assignForm.data.effective_from}
                                    onChange={(e) => assignForm.setData('effective_from', e.target.value)}
                                    className="rounded-lg border border-slate-300 px-3 py-2 text-xs"
                                />
                                <input
                                    type="date"
                                    value={assignForm.data.effective_to}
                                    onChange={(e) => assignForm.setData('effective_to', e.target.value)}
                                    className="rounded-lg border border-slate-300 px-3 py-2 text-xs"
                                />
                            </div>
                            <button
                                type="submit"
                                disabled={assignForm.processing}
                                className="w-full rounded-lg bg-slate-900 px-4 py-2 text-xs font-semibold text-white hover:bg-slate-800"
                            >
                                Tugaskan Jadwal
                            </button>
                        </form>

                        <div className="mt-4 divide-y divide-slate-100 text-xs">
                            {assignments.map((a) => (
                                <div key={a.id} className="flex items-center justify-between py-2">
                                    <div>
                                        <p className="font-medium text-slate-900">{a.user?.name}</p>
                                        <p className="text-slate-500">
                                            {a.schedule?.name} · {a.effective_from}
                                        </p>
                                    </div>
                                    <button
                                        type="button"
                                        onClick={() => router.delete(`/schedule-assignments/${a.id}`)}
                                        className="text-rose-600 hover:underline"
                                    >
                                        Hapus
                                    </button>
                                </div>
                            ))}
                        </div>
                    </section>

                    <section className="rounded-2xl border border-slate-200 bg-white p-6 shadow-xs">
                        <h2 className="text-base font-semibold text-slate-900">Hari Libur</h2>
                        <form onSubmit={submitHoliday} className="mt-4 space-y-3">
                            <input
                                type="date"
                                required
                                value={holidayForm.data.holiday_date}
                                onChange={(e) => holidayForm.setData('holiday_date', e.target.value)}
                                className="w-full rounded-lg border border-slate-300 px-3 py-2 text-sm"
                            />
                            <input
                                type="text"
                                required
                                placeholder="Nama hari libur"
                                value={holidayForm.data.name}
                                onChange={(e) => holidayForm.setData('name', e.target.value)}
                                className="w-full rounded-lg border border-slate-300 px-3 py-2 text-sm"
                            />
                            <button
                                type="submit"
                                disabled={holidayForm.processing}
                                className="w-full rounded-lg bg-slate-900 px-4 py-2 text-xs font-semibold text-white hover:bg-slate-800"
                            >
                                Tambah Hari Libur
                            </button>
                        </form>

                        <div className="mt-4 divide-y divide-slate-100 text-xs">
                            {holidays.map((h) => (
                                <div key={h.id} className="flex items-center justify-between py-2">
                                    <div>
                                        <p className="font-medium text-slate-900">{h.name}</p>
                                        <p className="font-mono text-slate-500">{h.holiday_date}</p>
                                    </div>
                                    <button
                                        type="button"
                                        onClick={() => router.delete(`/holidays/${h.id}`)}
                                        className="text-rose-600 hover:underline"
                                    >
                                        Hapus
                                    </button>
                                </div>
                            ))}
                        </div>
                    </section>
                </div>
            </div>
        </AppLayout>
    );
}
