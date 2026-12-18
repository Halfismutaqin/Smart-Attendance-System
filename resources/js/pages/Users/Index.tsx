import { router, useForm } from '@inertiajs/react';
import { useState, type FormEvent } from 'react';

import AppLayout from '@/layouts/AppLayout';
import type { UserRecord, UserRole } from '@/types';

interface UsersIndexProps {
    users: UserRecord[];
    departments: string[];
    filters: {
        search: string;
        department: string;
        status: string;
    };
}

export default function UsersIndex({ users, departments, filters }: UsersIndexProps) {
    const [search, setSearch] = useState(filters.search);
    const [department, setDepartment] = useState(filters.department);
    const [status, setStatus] = useState(filters.status);
    const [modalOpen, setModalOpen] = useState(false);
    const [editing, setEditing] = useState<UserRecord | null>(null);

    const form = useForm<{
        employee_number: string;
        full_name: string;
        email: string;
        password: string;
        department: string;
        position: string;
        phone: string;
        role: UserRole;
        is_active: boolean;
        avatar: File | null;
    }>({
        employee_number: '',
        full_name: '',
        email: '',
        password: '',
        department: '',
        position: '',
        phone: '',
        role: 'employee',
        is_active: true,
        avatar: null,
    });

    function applyFilters(e: FormEvent) {
        e.preventDefault();
        router.get('/users', { search, department, status }, { preserveState: true, replace: true });
    }

    function openCreate() {
        setEditing(null);
        form.reset();
        form.setData({
            employee_number: '',
            full_name: '',
            email: '',
            password: '',
            department: '',
            position: '',
            phone: '',
            role: 'employee',
            is_active: true,
            avatar: null,
        });
        form.clearErrors();
        setModalOpen(true);
    }

    function openEdit(user: UserRecord) {
        setEditing(user);
        form.clearErrors();
        form.setData({
            employee_number: user.profile?.employee_number ?? '',
            full_name: user.profile?.full_name ?? user.name,
            email: user.email,
            password: '',
            department: user.profile?.department ?? '',
            position: user.profile?.position ?? '',
            phone: user.profile?.phone ?? '',
            role: user.role,
            is_active: user.is_active,
            avatar: null,
        });
        setModalOpen(true);
    }

    function submitForm(e: FormEvent) {
        e.preventDefault();
        if (editing) {
            form.put(`/users/${editing.id}`, {
                forceFormData: true,
                onSuccess: () => setModalOpen(false),
            });
        } else {
            form.post('/users', {
                forceFormData: true,
                onSuccess: () => setModalOpen(false),
            });
        }
    }

    function handleDelete(user: UserRecord) {
        if (window.confirm(`Hapus pengguna ${user.profile?.full_name ?? user.name}?`)) {
            router.delete(`/users/${user.id}`);
        }
    }

    return (
        <AppLayout
            title="Pengguna"
            subtitle="Manajemen data pegawai/siswa, peran akses, dan status biometrik"
            actions={
                <button
                    type="button"
                    onClick={openCreate}
                    className="rounded-lg bg-emerald-600 px-4 py-2 text-sm font-medium text-white shadow-xs transition hover:bg-emerald-500"
                >
                    + Tambah Pengguna
                </button>
            }
        >
            {/* Filter Bar */}
            <form
                onSubmit={applyFilters}
                className="mb-6 flex flex-wrap items-center gap-3 rounded-2xl border border-slate-200 bg-white p-4 shadow-xs"
            >
                <input
                    type="text"
                    value={search}
                    onChange={(e) => setSearch(e.target.value)}
                    placeholder="Cari nama, email, nomor induk..."
                    className="min-w-56 flex-1 rounded-lg border border-slate-300 px-3 py-2 text-sm focus:border-emerald-500 focus:outline-none"
                />
                <select
                    value={department}
                    onChange={(e) => setDepartment(e.target.value)}
                    className="rounded-lg border border-slate-300 px-3 py-2 text-sm focus:border-emerald-500 focus:outline-none"
                >
                    <option value="">Semua Departemen/Kelas</option>
                    {departments.map((dept) => (
                        <option key={dept} value={dept}>
                            {dept}
                        </option>
                    ))}
                </select>
                <select
                    value={status}
                    onChange={(e) => setStatus(e.target.value)}
                    className="rounded-lg border border-slate-300 px-3 py-2 text-sm focus:border-emerald-500 focus:outline-none"
                >
                    <option value="">Semua Status</option>
                    <option value="active">Aktif</option>
                    <option value="inactive">Nonaktif</option>
                </select>
                <button
                    type="submit"
                    className="rounded-lg bg-slate-900 px-4 py-2 text-sm font-medium text-white hover:bg-slate-800"
                >
                    Filter
                </button>
            </form>

            {/* Table */}
            <div className="overflow-hidden rounded-2xl border border-slate-200 bg-white shadow-xs">
                <div className="overflow-x-auto">
                    <table className="min-w-full divide-y divide-slate-200 text-sm">
                        <thead className="bg-slate-50 text-left text-xs font-semibold uppercase tracking-wider text-slate-500">
                            <tr>
                                <th className="px-4 py-3">Pengguna</th>
                                <th className="px-4 py-3">Nomor Induk</th>
                                <th className="px-4 py-3">Departemen / Jabatan</th>
                                <th className="px-4 py-3">Peran</th>
                                <th className="px-4 py-3">Wajah</th>
                                <th className="px-4 py-3">Status</th>
                                <th className="px-4 py-3 text-right">Aksi</th>
                            </tr>
                        </thead>
                        <tbody className="divide-y divide-slate-100">
                            {users.length === 0 ? (
                                <tr>
                                    <td colSpan={7} className="px-4 py-10 text-center text-slate-400">
                                        Tidak ada data pengguna ditemukan.
                                    </td>
                                </tr>
                            ) : (
                                users.map((u) => (
                                    <tr key={u.id} className="hover:bg-slate-50/60">
                                        <td className="px-4 py-3">
                                            <div className="flex items-center gap-3">
                                                {u.profile?.avatar_path ? (
                                                    <img
                                                        src={`/storage/${u.profile.avatar_path}`}
                                                        alt={u.profile.full_name}
                                                        className="h-9 w-9 rounded-full object-cover ring-1 ring-slate-200"
                                                    />
                                                ) : (
                                                    <div className="flex h-9 w-9 items-center justify-center rounded-full bg-slate-200 text-xs font-semibold text-slate-700">
                                                        {(u.profile?.full_name ?? u.name).slice(0, 2).toUpperCase()}
                                                    </div>
                                                )}
                                                <div>
                                                    <div className="font-medium text-slate-900">
                                                        {u.profile?.full_name ?? u.name}
                                                    </div>
                                                    <div className="text-xs text-slate-500">{u.email}</div>
                                                </div>
                                            </div>
                                        </td>
                                        <td className="px-4 py-3 font-mono text-xs text-slate-700">
                                            {u.profile?.employee_number ?? '-'}
                                        </td>
                                        <td className="px-4 py-3">
                                            <div className="text-slate-900">{u.profile?.department ?? '-'}</div>
                                            <div className="text-xs text-slate-500">{u.profile?.position ?? '-'}</div>
                                        </td>
                                        <td className="px-4 py-3">
                                            <span className="rounded-full bg-slate-100 px-2.5 py-0.5 text-xs font-medium uppercase text-slate-700">
                                                {u.role}
                                            </span>
                                        </td>
                                        <td className="px-4 py-3">
                                            {u.face_profile ? (
                                                <span className="rounded-full bg-emerald-100 px-2.5 py-0.5 text-xs font-medium text-emerald-800">
                                                    Terdaftar ({u.face_profile.sample_count} sampel)
                                                </span>
                                            ) : (
                                                <span className="rounded-full bg-slate-100 px-2.5 py-0.5 text-xs font-medium text-slate-500">
                                                    Belum
                                                </span>
                                            )}
                                        </td>
                                        <td className="px-4 py-3">
                                            <span
                                                className={`rounded-full px-2.5 py-0.5 text-xs font-medium ${
                                                    u.is_active
                                                        ? 'bg-emerald-100 text-emerald-800'
                                                        : 'bg-rose-100 text-rose-800'
                                                }`}
                                            >
                                                {u.is_active ? 'Aktif' : 'Nonaktif'}
                                            </span>
                                        </td>
                                        <td className="px-4 py-3 text-right">
                                            <div className="inline-flex gap-2">
                                                <button
                                                    type="button"
                                                    onClick={() => openEdit(u)}
                                                    className="rounded-md border border-slate-200 px-2.5 py-1 text-xs font-medium text-slate-700 hover:bg-slate-100"
                                                >
                                                    Edit
                                                </button>
                                                <button
                                                    type="button"
                                                    onClick={() => handleDelete(u)}
                                                    className="rounded-md border border-rose-200 px-2.5 py-1 text-xs font-medium text-rose-700 hover:bg-rose-50"
                                                >
                                                    Hapus
                                                </button>
                                            </div>
                                        </td>
                                    </tr>
                                ))
                            )}
                        </tbody>
                    </table>
                </div>
            </div>

            {/* Modal Form */}
            {modalOpen && (
                <div className="fixed inset-0 z-50 flex items-center justify-center bg-slate-950/60 p-4">
                    <div className="max-h-[90vh] w-full max-w-lg overflow-y-auto rounded-2xl bg-white p-6 shadow-2xl">
                        <div className="mb-4 flex items-center justify-between">
                            <h2 className="text-lg font-semibold text-slate-900">
                                {editing ? 'Edit Pengguna' : 'Tambah Pengguna Baru'}
                            </h2>
                            <button
                                type="button"
                                onClick={() => setModalOpen(false)}
                                className="text-slate-400 hover:text-slate-600"
                            >
                                ✕
                            </button>
                        </div>

                        <form onSubmit={submitForm} className="space-y-4">
                            <div className="grid grid-cols-1 gap-4 sm:grid-cols-2">
                                <div>
                                    <label className="block text-xs font-medium text-slate-700">Nomor Induk</label>
                                    <input
                                        type="text"
                                        required
                                        value={form.data.employee_number}
                                        onChange={(e) => form.setData('employee_number', e.target.value)}
                                        className="mt-1 w-full rounded-lg border border-slate-300 px-3 py-2 text-sm"
                                    />
                                    {form.errors.employee_number && (
                                        <p className="mt-1 text-xs text-rose-600">{form.errors.employee_number}</p>
                                    )}
                                </div>
                                <div>
                                    <label className="block text-xs font-medium text-slate-700">Nama Lengkap</label>
                                    <input
                                        type="text"
                                        required
                                        value={form.data.full_name}
                                        onChange={(e) => form.setData('full_name', e.target.value)}
                                        className="mt-1 w-full rounded-lg border border-slate-300 px-3 py-2 text-sm"
                                    />
                                    {form.errors.full_name && (
                                        <p className="mt-1 text-xs text-rose-600">{form.errors.full_name}</p>
                                    )}
                                </div>
                            </div>

                            <div className="grid grid-cols-1 gap-4 sm:grid-cols-2">
                                <div>
                                    <label className="block text-xs font-medium text-slate-700">Email</label>
                                    <input
                                        type="email"
                                        required
                                        value={form.data.email}
                                        onChange={(e) => form.setData('email', e.target.value)}
                                        className="mt-1 w-full rounded-lg border border-slate-300 px-3 py-2 text-sm"
                                    />
                                    {form.errors.email && (
                                        <p className="mt-1 text-xs text-rose-600">{form.errors.email}</p>
                                    )}
                                </div>
                                <div>
                                    <label className="block text-xs font-medium text-slate-700">
                                        Password {editing ? '(opsional)' : ''}
                                    </label>
                                    <input
                                        type="password"
                                        required={!editing}
                                        value={form.data.password}
                                        onChange={(e) => form.setData('password', e.target.value)}
                                        className="mt-1 w-full rounded-lg border border-slate-300 px-3 py-2 text-sm"
                                    />
                                    {form.errors.password && (
                                        <p className="mt-1 text-xs text-rose-600">{form.errors.password}</p>
                                    )}
                                </div>
                            </div>

                            <div className="grid grid-cols-1 gap-4 sm:grid-cols-2">
                                <div>
                                    <label className="block text-xs font-medium text-slate-700">
                                        Departemen / Kelas
                                    </label>
                                    <input
                                        type="text"
                                        required
                                        value={form.data.department}
                                        onChange={(e) => form.setData('department', e.target.value)}
                                        className="mt-1 w-full rounded-lg border border-slate-300 px-3 py-2 text-sm"
                                    />
                                </div>
                                <div>
                                    <label className="block text-xs font-medium text-slate-700">Jabatan</label>
                                    <input
                                        type="text"
                                        required
                                        value={form.data.position}
                                        onChange={(e) => form.setData('position', e.target.value)}
                                        className="mt-1 w-full rounded-lg border border-slate-300 px-3 py-2 text-sm"
                                    />
                                </div>
                            </div>

                            <div className="grid grid-cols-1 gap-4 sm:grid-cols-2">
                                <div>
                                    <label className="block text-xs font-medium text-slate-700">Peran</label>
                                    <select
                                        value={form.data.role}
                                        onChange={(e) => form.setData('role', e.target.value as UserRole)}
                                        className="mt-1 w-full rounded-lg border border-slate-300 px-3 py-2 text-sm"
                                    >
                                        <option value="employee">Employee</option>
                                        <option value="operator">Operator</option>
                                        <option value="admin">Admin</option>
                                    </select>
                                </div>
                                <div>
                                    <label className="block text-xs font-medium text-slate-700">Foto Profil</label>
                                    <input
                                        type="file"
                                        accept="image/jpeg,image/png,image/webp"
                                        onChange={(e) => form.setData('avatar', e.target.files?.[0] ?? null)}
                                        className="mt-1 block w-full text-xs text-slate-600"
                                    />
                                </div>
                            </div>

                            <label className="flex items-center gap-2 text-sm text-slate-700">
                                <input
                                    type="checkbox"
                                    checked={form.data.is_active}
                                    onChange={(e) => form.setData('is_active', e.target.checked)}
                                    className="h-4 w-4 rounded border-slate-300 text-emerald-600"
                                />
                                Akun aktif
                            </label>

                            <div className="flex justify-end gap-2 pt-2">
                                <button
                                    type="button"
                                    onClick={() => setModalOpen(false)}
                                    className="rounded-lg border border-slate-300 px-4 py-2 text-sm font-medium text-slate-700 hover:bg-slate-50"
                                >
                                    Batal
                                </button>
                                <button
                                    type="submit"
                                    disabled={form.processing}
                                    className="rounded-lg bg-emerald-600 px-4 py-2 text-sm font-medium text-white hover:bg-emerald-500 disabled:opacity-50"
                                >
                                    {form.processing ? 'Menyimpan...' : 'Simpan'}
                                </button>
                            </div>
                        </form>
                    </div>
                </div>
            )}
        </AppLayout>
    );
}
