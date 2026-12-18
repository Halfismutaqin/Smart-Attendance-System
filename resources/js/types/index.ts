export type UserRole = 'admin' | 'operator' | 'employee';

export type AttendanceStatus = 'present' | 'late' | 'absent' | 'holiday' | 'leave';

export type DeviceStatus = 'online' | 'offline' | 'maintenance';

export type AttendanceEventType =
    | 'check_in'
    | 'check_out'
    | 'duplicate_blocked'
    | 'unknown_face'
    | 'no_face'
    | 'multiple_faces'
    | 'schedule_rejected'
    | 'liveness_failed'
    | 'error';

export interface AuthUser {
    id: number;
    name: string;
    email: string;
    role: UserRole;
    is_active: boolean;
}

export interface SharedPageProps {
    [key: string]: unknown;
    name: string;
    auth: {
        user: AuthUser | null;
    };
    status?: string | null;
}

export interface UserProfileRecord {
    id: number;
    user_id: number;
    employee_number: string;
    full_name: string;
    department: string;
    position: string;
    phone: string | null;
    avatar_path: string | null;
}

export interface FaceProfileRecord {
    id: number;
    user_id: number;
    model_name: string;
    model_version: string;
    embedding_dim: number;
    sample_count: number;
    is_active: boolean;
    registered_at: string;
}

export interface UserRecord {
    id: number;
    name: string;
    email: string;
    role: UserRole;
    is_active: boolean;
    created_at: string;
    profile?: UserProfileRecord | null;
    face_profile?: FaceProfileRecord | null;
}

export interface DeviceRecord {
    id: number;
    device_id: string;
    name: string;
    location: string;
    status: DeviceStatus;
    last_heartbeat_at: string | null;
    firmware_version: string | null;
    ip_address: string | null;
    is_active: boolean;
}

export interface DeviceApiKeyRecord {
    id: number;
    device_id: number;
    name: string;
    key_prefix: string;
    last_used_at: string | null;
    expires_at: string | null;
    revoked_at: string | null;
    created_at: string;
}

export interface DeviceLogRecord {
    id: number;
    device_id: number;
    level: string;
    event_type: string;
    message: string;
    ip_address: string | null;
    created_at: string;
    device?: DeviceRecord;
}

export interface DeviceSummary {
    device: DeviceRecord;
    effective_status: DeviceStatus;
    active_key_count: number;
    api_keys: DeviceApiKeyRecord[];
}

export interface ScheduleRecord {
    id: number;
    code: string;
    name: string;
    work_days: number;
    check_in_start: string;
    check_in_time: string;
    late_tolerance_minutes: number;
    check_out_start: string;
    check_out_time: string;
    check_out_end: string;
    duplicate_cooldown_seconds: number;
    is_default: boolean;
    is_active: boolean;
}

export interface ScheduleAssignmentRecord {
    id: number;
    user_id: number;
    schedule_id: number;
    effective_from: string;
    effective_to: string | null;
    user?: UserRecord;
    schedule?: ScheduleRecord;
}

export interface HolidayRecord {
    id: number;
    holiday_date: string;
    name: string;
    description: string | null;
    is_national: boolean;
}

export interface AttendanceRecord {
    id: number;
    user_id: number;
    device_id: number | null;
    schedule_id: number | null;
    attendance_date: string;
    check_in_at: string | null;
    check_out_at: string | null;
    status: AttendanceStatus;
    late_minutes: number;
    check_in_confidence: number | null;
    check_out_confidence: number | null;
    check_in_photo_path: string | null;
    check_out_photo_path: string | null;
    notes: string | null;
    user?: UserRecord;
    device?: DeviceRecord | null;
    schedule?: ScheduleRecord | null;
}

export interface AttendanceLogRecord {
    id: number;
    event_type: AttendanceEventType;
    similarity_score: number | null;
    threshold_used: number | null;
    model_version: string | null;
    captured_at: string;
    message: string;
    created_at: string;
    user?: UserRecord | null;
    device?: DeviceRecord | null;
}

export interface SettingRecord {
    id: number;
    key: string;
    value: string;
    value_type: string;
    group: string;
    description: string | null;
}
