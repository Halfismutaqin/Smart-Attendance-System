import { Head, Link, router, usePage } from '@inertiajs/react';
import { useState, type ReactNode } from 'react';

import type { SharedPageProps } from '@/types';

interface NavItem {
    label: string;
    href: string;
    roles?: Array<'admin' | 'operator' | 'employee'>;
}

const NAV_ITEMS: NavItem[] = [
    { label: 'Dashboard', href: '/dashboard' },
    { label: 'Pengguna', href: '/users', roles: ['admin', 'operator'] },
    { label: 'Registrasi Wajah', href: '/face-registration', roles: ['admin', 'operator'] },
    { label: 'Absensi', href: '/attendance' },
    { label: 'Jadwal', href: '/schedules', roles: ['admin', 'operator'] },
    { label: 'Perangkat', href: '/devices', roles: ['admin'] },
    { label: 'Laporan', href: '/reports', roles: ['admin', 'operator'] },
    { label: 'Pengaturan', href: '/settings', roles: ['admin'] },
    { label: 'Terminal Tablet (Kiosk)', href: '/kiosk' },
];

interface AppLayoutProps {
    title: string;
    subtitle?: string;
    actions?: ReactNode;
    children: ReactNode;
}

export default function AppLayout({ title, subtitle, actions, children }: AppLayoutProps) {
    const page = usePage<SharedPageProps>();
    const [sidebarOpen, setSidebarOpen] = useState(false);

    const user = page.props.auth?.user ?? null;
    const status = typeof page.props.status === 'string' ? page.props.status : null;
    const flash = (page as { flash?: Record<string, unknown> }).flash ?? {};
    const toast = typeof flash.toast === 'string' ? flash.toast : null;
    const currentUrl = page.url.split('?')[0] ?? '/';

    const visibleNav = NAV_ITEMS.filter((item) => {
        if (!item.roles || !user) {
            return true;
        }
        return item.roles.includes(user.role);
    });

    function handleLogout() {
        router.post('/logout');
    }

    return (
        <>
            <Head title={`${title} — Smart Attendance System`} />
            <div className="flex min-h-screen bg-slate-50 text-slate-900">
                {/* Mobile Backdrop */}
                {sidebarOpen && (
                    <button
                        type="button"
                        aria-label="Tutup menu"
                        onClick={() => setSidebarOpen(false)}
                        className="fixed inset-0 z-30 bg-slate-950/50 lg:hidden"
                    />
                )}

                {/* Sidebar */}
                <aside
                    className={`fixed inset-y-0 left-0 z-40 flex w-64 flex-col bg-slate-950 text-slate-100 transition-transform lg:static lg:translate-x-0 ${
                        sidebarOpen ? 'translate-x-0' : '-translate-x-full'
                    }`}
                >
                    <div className="flex h-16 items-center gap-3 border-b border-slate-800 px-5">
                        <div className="flex h-9 w-9 shrink-0 items-center justify-center rounded-lg bg-emerald-500/20 text-emerald-400 ring-1 ring-emerald-500/30">
                            <svg
                                className="h-5 w-5"
                                fill="none"
                                viewBox="0 0 24 24"
                                strokeWidth={1.75}
                                stroke="currentColor"
                            >
                                <path
                                    strokeLinecap="round"
                                    strokeLinejoin="round"
                                    d="M6.827 6.175A2.31 2.31 0 0 1 5.186 7.23c-.38.054-.757.112-1.134.175C2.999 7.58 2.25 8.507 2.25 9.574V18a2.25 2.25 0 0 0 2.25 2.25h15A2.25 2.25 0 0 0 21.75 18V9.574c0-1.067-.75-1.994-1.802-2.169a47.865 47.865 0 0 0-1.134-.175 2.31 2.31 0 0 1-1.64-1.055l-.822-1.316a2.192 2.192 0 0 0-1.736-1.039 48.774 48.774 0 0 0-5.232 0 2.192 2.192 0 0 0-1.736 1.039l-.821 1.316Z"
                                />
                                <path
                                    strokeLinecap="round"
                                    strokeLinejoin="round"
                                    d="M16.5 12.75a4.5 4.5 0 1 1-9 0 4.5 4.5 0 0 1 9 0Z"
                                />
                            </svg>
                        </div>
                        <div className="min-w-0">
                            <div className="truncate text-sm font-semibold tracking-tight text-white">
                                Smart Attendance
                            </div>
                            <div className="truncate text-[11px] text-slate-400">Laravel Rust · Face AI</div>
                        </div>
                    </div>

                    <nav className="flex-1 space-y-1 overflow-y-auto px-3 py-4">
                        {visibleNav.map((item) => {
                            const active = currentUrl === item.href || currentUrl.startsWith(`${item.href}/`);
                            return (
                                <Link
                                    key={item.href}
                                    href={item.href}
                                    onClick={() => setSidebarOpen(false)}
                                    className={`flex items-center rounded-lg px-3 py-2 text-sm font-medium transition ${
                                        active
                                            ? 'bg-emerald-500/15 text-emerald-300 ring-1 ring-emerald-500/30'
                                            : 'text-slate-300 hover:bg-slate-900 hover:text-white'
                                    }`}
                                >
                                    {item.label}
                                </Link>
                            );
                        })}
                    </nav>

                    {user && (
                        <div className="border-t border-slate-800 p-4">
                            <div className="mb-3 min-w-0">
                                <p className="truncate text-sm font-medium text-white">{user.name}</p>
                                <p className="truncate text-xs text-slate-400">
                                    {user.email} · <span className="uppercase">{user.role}</span>
                                </p>
                            </div>
                            <button
                                type="button"
                                onClick={handleLogout}
                                className="w-full rounded-lg border border-slate-700 bg-slate-900 px-3 py-1.5 text-xs font-medium text-slate-200 transition hover:bg-slate-800"
                            >
                                Keluar
                            </button>
                        </div>
                    )}
                </aside>

                {/* Main Content */}
                <div className="flex min-w-0 flex-1 flex-col">
                    <header className="sticky top-0 z-20 flex h-16 items-center justify-between border-b border-slate-200 bg-white/90 px-4 backdrop-blur lg:px-8">
                        <div className="flex items-center gap-3">
                            <button
                                type="button"
                                onClick={() => setSidebarOpen(true)}
                                className="rounded-lg border border-slate-200 p-2 text-slate-600 hover:bg-slate-100 lg:hidden"
                                aria-label="Buka menu"
                            >
                                <svg className="h-5 w-5" fill="none" viewBox="0 0 24 24" stroke="currentColor">
                                    <path
                                        strokeLinecap="round"
                                        strokeLinejoin="round"
                                        strokeWidth={2}
                                        d="M4 6h16M4 12h16M4 18h16"
                                    />
                                </svg>
                            </button>
                            <div>
                                <h1 className="text-lg font-semibold tracking-tight text-slate-900">{title}</h1>
                                {subtitle && <p className="text-xs text-slate-500">{subtitle}</p>}
                            </div>
                        </div>
                        {actions && <div className="flex items-center gap-2">{actions}</div>}
                    </header>

                    <main className="flex-1 p-4 lg:p-8">
                        {(status || toast) && (
                            <div
                                role="status"
                                className="mb-6 rounded-xl border border-emerald-200 bg-emerald-50 px-4 py-3 text-sm font-medium text-emerald-800"
                            >
                                {toast ?? status}
                            </div>
                        )}
                        {children}
                    </main>
                </div>
            </div>
        </>
    );
}
