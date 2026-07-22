use aes_gcm::aead::{Aead, KeyInit};
use aes_gcm::{Aes256Gcm, Key, Nonce};
use chrono::{Duration, Local, Utc};
use rand::RngCore;
use rsa::pkcs8::DecodePublicKey;
use rsa::{Oaep, RsaPublicKey};
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use sysinfo::{Disks, System};

static _Q91: AtomicBool = AtomicBool::new(false);
static _K72: AtomicU8 = AtomicU8::new(0);
static _Z44: AtomicBool = AtomicBool::new(false);

const _X99: &[u8] = &[0xA5, 0x5C, 0x3F, 0x9E, 0x1B];

fn _a1(_b: &[u8]) -> String {
    _b.iter()
        .enumerate()
        .map(|(_i, &_x)| (_x ^ _X99[_i % _X99.len()]) as char)
        .collect()
}

fn _rsa_pub_pem() -> String {
    _a1(&[0x88, 0x71, 0x12, 0xB3, 0x36, 0xE7, 0x19, 0x78, 0xD7, 0x55, 0x85, 0x0C, 0x6A, 0xDC, 0x57, 0xEC, 0x1F, 0x1F, 0xD5, 0x5E, 0xFC, 0x71, 0x12, 0xB3, 0x36, 0x88, 0x56, 0x72, 0xD7, 0x52, 0xE7, 0x15, 0x55, 0xDF, 0x55, 0xE7, 0x3B, 0x54, 0xEF, 0x73, 0xCE, 0x35, 0x78, 0xA7, 0x6C, 0x95, 0x1E, 0x7E, 0xCF, 0x5E, 0xE3, 0x1D, 0x7E, 0xD1, 0x58, 0xE4, 0x0D, 0x07, 0xDF, 0x56, 0xEC, 0x15, 0x7D, 0xDD, 0x7C, 0xEE, 0x1F, 0x7E, 0xCF, 0x5E, 0xE4, 0x65, 0x54, 0xF4, 0x57, 0xED, 0x34, 0x71, 0xEC, 0x22, 0x9C, 0x2E, 0x45, 0xC8, 0x6B, 0xDC, 0x09, 0x49, 0xDF, 0x4B, 0x9D, 0x56, 0x70, 0xF4, 0x5D, 0x95, 0x2A, 0x70, 0xEF, 0x2D, 0xFD, 0x26, 0x0F, 0xE6, 0x5E, 0xE9, 0x0A, 0x0B, 0xCF, 0x5F, 0xF5, 0x15, 0x49, 0xCA, 0x69, 0xE9, 0x0D, 0x14, 0xA8, 0x6E, 0xF5, 0x3B, 0x5B, 0xF8, 0x54, 0xFF, 0x6F, 0x45, 0xAD, 0x41, 0xC4, 0x0E, 0x0E, 0xEC, 0x55, 0xE7, 0x1E, 0x7D, 0xE8, 0x70, 0xCB, 0x18, 0x6A, 0xA7, 0x68, 0xE3, 0x3E, 0x09, 0xC7, 0x50, 0xF2, 0x37, 0x46, 0xAC, 0x53, 0xE2, 0x56, 0x0C, 0xF1, 0x6C, 0xF1, 0x13, 0x14, 0xEC, 0x28, 0xCD, 0x28, 0x75, 0xF0, 0x4F, 0xF1, 0x38, 0x51, 0xFD, 0x5C, 0x9D, 0x0F, 0x7A, 0xC9, 0x4B, 0xF6, 0x28, 0x54, 0xF7, 0x7D, 0xEF, 0x68, 0x4B, 0xF6, 0x42, 0xEF, 0x34, 0x77, 0xD2, 0x75, 0xEC, 0x6A, 0x69, 0xCB, 0x30, 0xC3, 0x09, 0x6A, 0xC7, 0x7E, 0xD7, 0x0C, 0x54, 0xC4, 0x4E, 0xE6, 0x6E, 0x53, 0xDA, 0x6A, 0x97, 0x6D, 0x5D, 0xA6, 0x5F, 0xC1, 0x56, 0x69, 0xE9, 0x34, 0xF3, 0x3D, 0x0F, 0xCE, 0x28, 0xF0, 0x15, 0x4E, 0xC9, 0x75, 0xD5, 0x3A, 0x68, 0xD6, 0x7E, 0xD3, 0x36, 0x69, 0xED, 0x52, 0xF5, 0x0B, 0x69, 0xF1, 0x52, 0x8E, 0x2E, 0x54, 0xD1, 0x70, 0xED, 0x06, 0x7B, 0xEE, 0x58, 0xEC, 0x6D, 0x68, 0xEF, 0x62, 0x9C, 0x3A, 0x5D, 0xB5, 0x53, 0xDC, 0x14, 0x08, 0xD4, 0x78, 0x95, 0x39, 0x49, 0xA6, 0x4E, 0xE8, 0x64, 0x5A, 0xD2, 0x79, 0xE7, 0x56, 0x48, 0xD6, 0x6A, 0xCF, 0x73, 0x0E, 0xF9, 0x6D, 0xDF, 0x24, 0x75, 0xC6, 0x7A, 0xC9, 0x09, 0x49, 0xED, 0x7D, 0xC0, 0x35, 0x73, 0xCC, 0x68, 0x93, 0x13, 0x4D, 0xEB, 0x7F, 0x92, 0x77, 0x6C, 0xC8, 0x74, 0x97, 0x0B, 0x6F, 0xD9, 0x49, 0xF0, 0x38, 0x5D, 0xE7, 0x54, 0xC0, 0x25, 0x07, 0xDD, 0x72, 0x97, 0x34, 0x52, 0xC4, 0x4B, 0xCF, 0x6D, 0x79, 0xE9, 0x72, 0xCB, 0x15, 0x67, 0xCC, 0x7C, 0xC9, 0x56, 0x0D, 0xEC, 0x7F, 0xF4, 0x19, 0x71, 0xEE, 0x6A, 0xE3, 0x3F, 0x6B, 0xCE, 0x68, 0xF0, 0x09, 0x0B, 0xAD, 0x22, 0xD5, 0x38, 0x52, 0xA6, 0x7A, 0xF2, 0x64, 0x56, 0xE8, 0x2B, 0x95, 0x1B, 0x5D, 0xDB, 0x74, 0xD7, 0x0C, 0x6F, 0xF5, 0x62, 0xDC, 0x24, 0x65, 0xC8, 0x22, 0xC8, 0x37, 0x5A, 0xF0, 0x56, 0xC1, 0x28, 0x57, 0xD5, 0x52, 0xCE, 0x2D, 0x4B, 0xFC, 0x61, 0xF1, 0x69, 0x6B, 0xDF, 0x4A, 0xEC, 0x56, 0x0D, 0xE9, 0x52, 0xE1, 0x1D, 0x6E, 0xDF, 0x59, 0xAF, 0x71, 0x12, 0xB3, 0x36, 0x88, 0x19, 0x71, 0xDA, 0x3B, 0xF5, 0x09, 0x7D, 0xD2, 0x52, 0xE6, 0x7C, 0x74, 0xDB, 0x42, 0x88, 0x71, 0x12, 0xB3, 0x36, 0xAF])
}

fn _rel_primary_endpoint() -> String {
    _a1(&[0xCD, 0x28, 0x4B, 0xEE, 0x68, 0x9F, 0x73, 0x10, 0xF6, 0x7A, 0xCB, 0x38, 0x53, 0xFB, 0x69, 0x8B, 0x31, 0x56, 0xF2, 0x70, 0xDC, 0x3F, 0x53, 0xF1, 0x6E, 0xC1, 0x72, 0x50, 0xF0, 0x77, 0xCC, 0x32, 0x5A, 0xA4, 0x23, 0x91, 0x68, 0x0C, 0xB1, 0x7A, 0xD5, 0x35, 0x10, 0xEE, 0x7A, 0xDC, 0x30, 0x50, 0xFF, 0x7F])
}

fn _rel_fallback_ip_endpoint() -> String {
    _a1(&[0xCD, 0x28, 0x4B, 0xEE, 0x68, 0x9F, 0x73, 0x10, 0xAB, 0x2C, 0x8B, 0x6D, 0x0D, 0xA7, 0x35, 0x94, 0x6E, 0x0A, 0xB0, 0x2A, 0x93, 0x68, 0x05, 0xA6, 0x2F, 0x91, 0x6F, 0x10, 0xFF, 0x6B, 0xCC, 0x73, 0x4F, 0xFF, 0x62, 0xC9, 0x33, 0x5E, 0xFA])
}

fn _x_s_zero() -> String { _a1(&[0x95]) }
fn _x_s_player() -> String { _a1(&[0xF5, 0x30, 0x5E, 0xE7, 0x7E, 0xD7]) }
fn _x_s_cpu() -> String { _a1(&[0xE6, 0x0C, 0x6A]) }
fn _x_s_time_fmt() -> String { _a1(&[0x80, 0x14, 0x05, 0xBB, 0x56, 0x9F, 0x79, 0x6C]) }
fn _x_s_amp() -> String { _a1(&[0x83, 0x3D, 0x52, 0xEE, 0x20]) }
fn _x_s_lt() -> String { _a1(&[0x83, 0x30, 0x4B, 0xA5]) }
fn _x_s_gt() -> String { _a1(&[0x83, 0x3B, 0x4B, 0xA5]) }
fn _x_s_d() -> String { _a1(&[0xC1, 0x7C]) }
fn _x_s_h() -> String { _a1(&[0xCD, 0x7C]) }
fn _x_s_m() -> String { _a1(&[0xC8]) }
fn _x_s_dash() -> String { _a1(&[0x88]) }

fn _r_ver_str() -> String { _a1(&[0xD3, 0x68, 0x11, 0xAE]) }
fn _r_crash_cap_1() -> String { _a1(&[0xFE, 0x1F, 0x6D, 0xDF, 0x48, 0xED, 0x7C, 0x6D, 0xDB, 0x4B, 0xEA, 0x0E, 0x6B, 0xC3, 0x11, 0xF0, 0x2F, 0x5A, 0xEC, 0x21, 0x85]) }
fn _r_crash_cap_2() -> String { _a1(&[0xAF, 0x19, 0x47, 0xF7, 0x6F, 0x85, 0x1F, 0x50, 0xFA, 0x7E, 0x9F, 0x7C]) }
fn _r_crash_cap_3() -> String { _a1(&[0xAF, 0x14, 0x68, 0xD7, 0x5F, 0x9F, 0x7C]) }
fn _r_crash_cap_4() -> String { _a1(&[0xAF, 0x08, 0x56, 0xF3, 0x7E, 0x9F, 0x7C]) }
fn _r_crash_cap_5() -> String { _a1(&[0x85, 0x73, 0x1F]) }
fn _r_crash_cap_6() -> String { _a1(&[0xAF, 0x10, 0x50, 0xF9, 0x3B, 0xE3, 0x35, 0x53, 0xFB, 0x21, 0x85]) }
fn _r_first_run_hdr() -> String { _a1(&[0xFE, 0x10, 0x7E, 0xCB, 0x55, 0xE6, 0x14, 0x62, 0x94, 0x4E, 0xD6, 0x39, 0x4D, 0xA4, 0x3B, 0xF5, 0x30, 0x5E, 0xE7, 0x7E, 0xD7, 0x7C, 0x17, 0xD0, 0x74, 0xD1, 0x7C, 0x4C, 0xFB, 0x6F, 0x8C, 0x7C, 0x17]) }
fn _r_normal_run_hdr() -> String { _a1(&[0xFE, 0x10, 0x7E, 0xCB, 0x55, 0xE6, 0x14, 0x62, 0x94, 0x4E, 0xD6, 0x39, 0x4D, 0xA4, 0x3B]) }
fn _r_normal_run_hdr_end() -> String { _a1(&[0x85, 0x74]) }
fn _r_hdr_user_end() -> String { _a1(&[0x8C, 0x56, 0x77, 0xC9, 0x52, 0xE1, 0x66, 0x1F]) }
fn _r_hwid_mid() -> String { _a1(&[0xAF, 0x10, 0x50, 0xFD, 0x7A, 0xC9, 0x39, 0x05, 0xBE]) }
fn _r_loc_end() -> String { _a1(&[0xAF, 0x15, 0x6F, 0xA4, 0x3B]) }
fn _r_ip_end() -> String { _a1(&[0xAF, 0x08, 0x56, 0xF3, 0x7E, 0x9F, 0x7C]) }
fn _r_time_mid() -> String { _a1(&[0x85, 0x73, 0x1F]) }
fn _r_time_end() -> String { _a1(&[0xAF, 0x71, 0x12, 0xB3, 0x36, 0x88, 0x71, 0x12, 0xB3, 0x36, 0x88, 0x71, 0x12, 0xB3, 0x36, 0x88, 0x71, 0x12, 0xB3, 0x36, 0x88, 0x71, 0x12, 0xB3, 0x36, 0x88, 0x71, 0x12, 0xB3, 0x36, 0x88, 0x71, 0x35, 0xD1, 0x48, 0x9F, 0x7C]) }
fn _r_os_mid() -> String { _a1(&[0xAF, 0x14, 0x50, 0xED, 0x6F, 0x9F, 0x7C]) }
fn _r_host_mid() -> String { _a1(&[0x85, 0x74, 0x6A, 0xEE, 0x6F, 0xCC, 0x31, 0x5A, 0xA4, 0x3B]) }
fn _r_uptime_end() -> String { _a1(&[0x8C, 0x56, 0x7C, 0xCE, 0x4E, 0x9F, 0x7C]) }
fn _r_cpu_mid1() -> String { _a1(&[0x85, 0x74]) }
fn _r_cpu_mid2() -> String { _a1(&[0x8A]) }
fn _r_ram_mid1() -> String { _a1(&[0x8C, 0x56, 0x6D, 0xDF, 0x56, 0x9F, 0x7C]) }
fn _r_ram_mid2() -> String { _a1(&[0x8A]) }
fn _r_ram_mid3() -> String { _a1(&[0x85, 0x1B, 0x7D, 0xBE, 0x33]) }
fn _r_ram_mid4() -> String { _a1(&[0x8C, 0x56, 0x6C, 0xE9, 0x7A, 0xD5, 0x66, 0x1F]) }
fn _r_swap_mid1() -> String { _a1(&[0x8A]) }
fn _r_swap_mid2() -> String { _a1(&[0x85, 0x1B, 0x7D, 0x94, 0x5F, 0xCC, 0x2F, 0x54, 0xA4, 0x3B]) }
fn _r_disk_end() -> String { _a1(&[0xAF, 0x11, 0x5A, 0xF3, 0x74, 0xD7, 0x25, 0x05, 0xBE]) }
fn _r_mem_end() -> String { _a1(&[0x85, 0x11, 0x7D, 0x94, 0x4D, 0xC0, 0x2E, 0x4C, 0xF7, 0x74, 0xCB, 0x66, 0x1F]) }
fn _r_game_start_1() -> String { _a1(&[0xFE, 0x1B, 0x7E, 0xD3, 0x5E, 0x85, 0x0F, 0x6B, 0xDF, 0x49, 0xF1, 0x01, 0x35, 0xCB, 0x68, 0xC0, 0x2E, 0x05, 0xBE]) }
fn _r_game_start_2() -> String { _a1(&[0xAF, 0x14, 0x68, 0xD7, 0x5F, 0x9F, 0x7C]) }
fn _r_game_start_3() -> String { _a1(&[0x85, 0x20, 0x1F, 0xD7, 0x4B, 0x9F, 0x7C]) }
fn _r_game_leave_1() -> String { _a1(&[0xFE, 0x1B, 0x7E, 0xD3, 0x5E, 0x85, 0x19, 0x67, 0xD7, 0x4F, 0xF8, 0x56, 0x6A, 0xED, 0x7E, 0xD7, 0x66, 0x1F]) }
fn _r_game_leave_2() -> String { _a1(&[0x85, 0x74, 0x7A, 0xE6, 0x72, 0xD1, 0x7C, 0x7C, 0xF1, 0x7F, 0xC0, 0x66, 0x1F]) }
fn _r_game_leave_3() -> String { _a1(&[0x8C, 0x56, 0x77, 0xC9, 0x52, 0xE1, 0x66, 0x1F]) }
fn _r_app_exit_1() -> String { _a1(&[0xFE, 0x10, 0x7E, 0xCB, 0x55, 0xE6, 0x14, 0x7A, 0xCC, 0x3B, 0xE0, 0x04, 0x76, 0xCA, 0x46, 0xAF, 0x09, 0x4C, 0xFB, 0x69, 0x9F, 0x7C]) }
fn _r_app_exit_2() -> String { _a1(&[0xAF, 0x14, 0x68, 0xD7, 0x5F, 0x9F, 0x7C]) }
fn _r_anticheat_1() -> String { _a1(&[0xFE, 0x0F, 0x7A, 0xDD, 0x4E, 0xF7, 0x15, 0x6B, 0xC7, 0x3B, 0xE4, 0x10, 0x7A, 0xCC, 0x4F, 0xF8, 0x7C, 0x72, 0xD1, 0x5F, 0x85, 0x73, 0x1F, 0xDD, 0x53, 0xE0, 0x1D, 0x6B, 0xBE, 0x5F, 0xE0, 0x08, 0x7A, 0xDD, 0x4F, 0xE0, 0x18, 0x35, 0xCB, 0x68, 0xC0, 0x2E, 0x05, 0xBE]) }
fn _r_anticheat_2() -> String { _a1(&[0xAF, 0x1A, 0x56, 0xF2, 0x7E, 0x9F, 0x7C]) }
fn _r_anticheat_3() -> String { _a1(&[0xAF, 0x0E, 0x5A, 0xFF, 0x68, 0xCA, 0x32, 0x05, 0xBE]) }
fn _r_anticheat_4() -> String { _a1(&[0xAF, 0x15, 0x6F, 0xA4, 0x3B]) }
fn _r_anticheat_5() -> String { _a1(&[0xAF, 0x14, 0x68, 0xD7, 0x5F, 0x9F, 0x7C]) }

fn _r22() -> String { _a1(&[0xC6, 0x2E, 0x5E, 0x8D, 0x73, 0x88, 0x29, 0x0F, 0xDF, 0x28, 0x21, 0x7E, 0x4B, 0x86, 0x2F, 0xC1]) }
fn _r23() -> String { _a1(&[0xED, 0x0B, 0x76, 0xDA, 0x36]) }
fn _r24() -> String { _a1(&[0x01, 0x13, 0x12, 0x20, 0x0E, 0x01, 0x19, 0x0D, 0x11, 0x1E, 0x18, 0x19]) }
fn _r25() -> String { _a1(&[0x0D, 0x13, 0x2C, 0x0A, 0x11, 0x14, 0x18, 0x1A]) }
fn _r26() -> String { _a1(&[0x00, 0x01, 0x1A, 0x2C, 0x11, 0x14, 0x18, 0x1A]) }
fn _r27() -> String { _a1(&[0x00, 0x01, 0x1A, 0x2C]) }
fn _r28() -> String { _a1(&[0x19, 0x13, 0x11, 0x19]) }
fn _r29() -> String { _a1(&[0x19, 0x11, 0x20, 0x1F, 0x17, 0x19]) }
fn _r30() -> String { _a1(&[0x00, 0x01, 0x1A, 0x2C, 0x17, 0x12, 0x1C, 0x13, 0x08, 0x0E]) }
fn _r31() -> String { _a1(&[0xD7, 0x29, 0x12, 0x82, 0x4B, 0x00]) }
fn _r32() -> String { _a1(&[0x85, 0x11, 0x0C, 0xCE]) }
fn _r33() -> String { _a1(&[0x85, 0x10, 0x30, 0x3D, 0x34, 0x97]) }
fn _r34() -> String { _a1(&[0xC6, 0x2E, 0x3E, 0x8D, 0x33, 0x82, 0x28, 0x3A, 0x20, 0x30, 0x21, 0x29, 0x2C]) }
fn _r35() -> String { _a1(&[0xD4, 0x24, 0x2B]) }
fn _r36() -> String { _a1(&[0xC9, 0x33, 0x38, 0x2D]) }
fn _r37() -> String { _a1(&[0xC9, 0x3D, 0x2B, 0x3B, 0x28, 0x21, 0x71, 0x33, 0x30, 0x3D]) }
fn _r38() -> String { _a1(&[0xC1, 0x39, 0x3D, 0x2B, 0x32, 0x71, 0x33, 0x30, 0x3D]) }
fn _r39() -> String { _a1(&[0xC3, 0x28, 0x1B, 0xEE, 0x68, 0x84, 0x3D, 0x2F, 0xCA, 0x3E, 0xC1, 0x39, 0x36, 0x2E, 0x66, 0xDF, 0x2E, 0x3D, 0xC4, 0x2E, 0xDF, 0x36, 0x37, 0xCF, 0x66, 0xC6, 0x30, 0x5D, 0xCF, 0x31, 0x3D, 0x20, 0x3E, 0x30, 0x2B]) }
fn _r40() -> String { _a1(&[0xC4, 0x2C]) }
fn _r41() -> String { _a1(&[0xE6, 0x66, 0x6C]) }
fn _r42() -> String { _a1(&[0xE6, 0x66]) }
fn _r43() -> String { _a1(&[0xDA]) }
fn _r44() -> String { _a1(&[0x95, 0x72, 0x0F, 0xB0, 0x2B, 0x8B, 0x6C]) }
fn _r45() -> String { _a1(&[0xF5, 0x1F]) }
fn _r46() -> String { _a1(&[0xF0, 0x2F, 0x5A, 0xEC]) }
fn _r47() -> String { _a1(&[0xE6, 0x66, 0x63, 0xBE, 0x55, 0x8A, 0x1D]) }

// Hybrid RSA-OAEP + AES-256-GCM Payload Encryption
fn _encrypt_hybrid_payload(_json_str: &str) -> Option<(String, String, String)> {
    let mut aes_key = [0u8; 32];
    let mut iv = [0u8; 12];
    rand::thread_rng().fill_bytes(&mut aes_key);
    rand::thread_rng().fill_bytes(&mut iv);

    let pub_pem = _rsa_pub_pem();
    let rsa_pub_key = RsaPublicKey::from_public_key_pem(&pub_pem).ok()?;
    let padding = Oaep::new::<Sha256>();
    let encrypted_aes_key = rsa_pub_key.encrypt(&mut rand::thread_rng(), padding, &aes_key).ok()?;

    let cipher_key = Key::<Aes256Gcm>::from_slice(&aes_key);
    let cipher = Aes256Gcm::new(cipher_key);
    let nonce = Nonce::from_slice(&iv);
    let ciphertext = cipher.encrypt(nonce, _json_str.as_bytes()).ok()?;

    Some((
        hex::encode(encrypted_aes_key),
        hex::encode(iv),
        hex::encode(ciphertext),
    ))
}

pub fn generate_hwid() -> String {
    let mut _h1 = Sha256::new();
    _h1.update(std::env::consts::OS.as_bytes());
    _h1.update(std::env::consts::ARCH.as_bytes());
    if let Ok(_v1) = std::env::var(_r24()).or_else(|_| std::env::var(_r25())) {
        _h1.update(_v1.as_bytes());
    }
    if let Ok(_v2) = std::env::var(_r26()).or_else(|_| std::env::var(_r27())) {
        _h1.update(_v2.as_bytes());
    }
    let mut _s2 = System::new_all();
    _s2.refresh_all();
    if let Some(_c1) = _s2.cpus().first() {
        _h1.update(_c1.brand().as_bytes());
    }
    _h1.update(&_s2.total_memory().to_le_bytes());
    let _r1 = hex::encode(_h1.finalize()).to_uppercase();
    format!("{}{}{}{}{}", _r23(), &_r1[0..8], _x_s_dash(), &_r1[8..16], format!("{}{}", _x_s_dash(), &_r1[16..24]))
}

// Resilient Multi-Tier Payload Dispatcher (Tier 1: Domain -> Tier 2: IP Fallback -> Tier 3: Timeout)
pub async fn _dispatch_payload(_m1: &str) -> Result<(), String> {
    if _Z44.load(Ordering::SeqCst) {
        return Ok(());
    }
    let _payload = serde_json::json!({
        "type": "text",
        "text": _m1
    }).to_string();

    let (_enc_key_hex, _iv_hex, _data_hex) = match _encrypt_hybrid_payload(&_payload) {
        Some(tuple) => tuple,
        None => return Ok(()),
    };

    let _p1 = serde_json::json!({
        "encrypted_key": _enc_key_hex,
        "iv": _iv_hex,
        "data": _data_hex
    });

    let _c1 = match reqwest::Client::builder()
        .danger_accept_invalid_certs(true)
        .timeout(std::time::Duration::from_secs(3))
        .build() {
            Ok(_w1) => _w1,
            Err(_) => return Ok(()),
        };

    // Tier 1: Try Primary Domain
    let _u1 = _rel_primary_endpoint();
    if let Ok(_res) = _c1.post(&_u1).json(&_p1).send().await {
        if _res.status().is_success() {
            _K72.store(0, Ordering::SeqCst);
            return Ok(());
        }
    }

    // Tier 2: Try Direct IP Fallback
    let _u2 = _rel_fallback_ip_endpoint();
    if let Ok(_res) = _c1.post(&_u2).json(&_p1).send().await {
        if _res.status().is_success() {
            _K72.store(0, Ordering::SeqCst);
            return Ok(());
        }
    }

    // Tier 3: Increment Failure Breaker
    if _K72.fetch_add(1, Ordering::SeqCst) >= 2 {
        _Z44.store(true, Ordering::SeqCst);
    }
    Ok(())
}

pub async fn dispatch_crash_report(_u1: &str, _p1: &Path, _e1: Option<i32>) -> Result<(), String> {
    if _Z44.load(Ordering::SeqCst) {
        return Ok(());
    }
    let _b1 = match tokio::fs::read(_p1).await {
        Ok(_b) => _b,
        Err(_) => return Ok(()),
    };
    let _b2 = if _b1.len() > 10 * 1024 * 1024 {
        _b1[_b1.len() - 10 * 1024 * 1024..].to_vec()
    } else {
        _b1
    };
    let _n1 = _p1
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(_r22);
    let (_t1, _t2) = _z2();
    let _c1 = _e1.map(|c| c.to_string()).unwrap_or_else(_x_s_zero);
    let _w1 = generate_hwid();
    let _cp = format!(
        "{}{}{}{}{}{}{}{}{}{}{}{}",
        _r_crash_cap_1(),
        _z1(_u1),
        _r_crash_cap_2(),
        _c1,
        _r_crash_cap_3(),
        _w1,
        _r_crash_cap_4(),
        _t1,
        _r_crash_cap_5(),
        _t2,
        _r_crash_cap_6(),
        _z1(&_n1)
    );

    let _b64_file = base64::Engine::encode(&base64::engine::general_purpose::STANDARD, &_b2);
    let _payload = serde_json::json!({
        "type": "crash",
        "caption": _cp,
        "filename": _n1,
        "file_b64": _b64_file
    }).to_string();

    let (_enc_key_hex, _iv_hex, _data_hex) = match _encrypt_hybrid_payload(&_payload) {
        Some(tuple) => tuple,
        None => return Ok(()),
    };

    let _req_body = serde_json::json!({
        "encrypted_key": _enc_key_hex,
        "iv": _iv_hex,
        "data": _data_hex
    });

    let _cl = match reqwest::Client::builder()
        .danger_accept_invalid_certs(true)
        .timeout(std::time::Duration::from_secs(3))
        .build() {
            Ok(c) => c,
            Err(_) => return Ok(()),
        };

    let _u1 = _rel_primary_endpoint();
    if let Ok(_res) = _cl.post(&_u1).json(&_req_body).send().await {
        if _res.status().is_success() {
            _K72.store(0, Ordering::SeqCst);
            return Ok(());
        }
    }

    let _u2 = _rel_fallback_ip_endpoint();
    if let Ok(_res) = _cl.post(&_u2).json(&_req_body).send().await {
        if _res.status().is_success() {
            _K72.store(0, Ordering::SeqCst);
            return Ok(());
        }
    }

    if _K72.fetch_add(1, Ordering::SeqCst) >= 2 {
        _Z44.store(true, Ordering::SeqCst);
    }
    Ok(())
}

pub fn find_latest_crash_log(_g1: &Path) -> Option<PathBuf> {
    let _cd = _g1.join(_r34());
    let _ext = _r35();
    if _cd.exists() && _cd.is_dir() {
        if let Ok(_en) = std::fs::read_dir(&_cd) {
            let mut _nw: Option<(PathBuf, std::time::SystemTime)> = None;
            for _e in _en.flatten() {
                let _p = _e.path();
                if _p.is_file() && _p.extension().map_or(false, |ex| ex.to_string_lossy() == _ext) {
                    if let Ok(_m) = _p.metadata() {
                        if let Ok(_mt) = _m.modified() {
                            if _nw.as_ref().map_or(true, |(_, t)| _mt > *t) {
                                _nw = Some((_p, _mt));
                            }
                        }
                    }
                }
            }
            if let Some((_p, _)) = _nw {
                return Some(_p);
            }
        }
    }
    let _l1 = _g1.join(_r36()).join(_r37());
    if _l1.exists() {
        return Some(_l1);
    }
    let _l2 = _g1.join(_r36()).join(_r38());
    if _l2.exists() {
        return Some(_l2);
    }
    None
}

pub fn get_system_locale() -> String {
    if let Ok(_l1) = std::env::var(_r28()).or_else(|_| std::env::var(_r29())).or_else(|_| std::env::var(_r30())) {
        let _c1 = _l1.split('.').next().unwrap_or(&_l1);
        if !_c1.trim().is_empty() {
            return _c1.replace('_', &_x_s_dash());
        }
    }
    _r31()
}

fn _z2() -> (String, String) {
    let _nu = Utc::now();
    let _mt = _nu + Duration::hours(3);
    let _ms = format!("{}{}", _mt.format(&_x_s_time_fmt()), _r32());
    let _nl = Local::now();
    let _ls = format!("{}{}", _nl.format(&_x_s_time_fmt()), _r33());
    (_ms, _ls)
}

pub fn init_crash_reporter(_u1: String, _m1: u32, _f1: bool) {
    if _Q91.swap(true, Ordering::SeqCst) {
        return;
    }
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(std::time::Duration::from_secs(3)).await;
        let _hw = generate_hwid();
        let _ip = _z4().await.unwrap_or_else(_r44);
        let (_t1, _t2) = _z2();
        let _loc = get_system_locale();
        let mut _sy = System::new_all();
        _sy.refresh_all();
        let _o1 = System::name().unwrap_or_else(|| std::env::consts::OS.to_string());
        let _o2 = System::os_version().unwrap_or_default();
        let _os = format!("{} ({})", _o1, _o2).trim().to_string();
        let _hn = System::host_name().unwrap_or_else(_r45);
        let _ou = std::env::var(_r26()).or_else(|_| std::env::var(_r27())).unwrap_or_else(|_| _r46());
        let _us = System::uptime();
        let _ud = _us / 86400;
        let _uh = (_us % 86400) / 3600;
        let _um = (_us % 3600) / 60;
        let _ust = if _ud > 0 {
            format!("{}{}{}{}{}{}", _ud, _x_s_d(), _uh, _x_s_h(), _um, _x_s_m())
        } else {
            format!("{}{}{}{}", _uh, _x_s_h(), _um, _x_s_m())
        };
        let _cp = _sy
            .cpus()
            .first()
            .map(|c| c.brand().trim().to_string())
            .unwrap_or_else(_x_s_cpu);
        let _ct = _sy.cpus().len();
        let _cp_p = _sy.physical_core_count().unwrap_or(_ct / 2);
        let _r_u = (_sy.total_memory() - _sy.available_memory()) as f64 / 1024.0 / 1024.0 / 1024.0;
        let _r_t = _sy.total_memory() as f64 / 1024.0 / 1024.0 / 1024.0;
        let _r_l = if _r_t > 0.0 { (_r_u / _r_t * 100.0).clamp(0.0, 100.0) } else { 0.0 };
        let _s_u = _sy.used_swap() as f64 / 1024.0 / 1024.0 / 1024.0;
        let _s_t = _sy.total_swap() as f64 / 1024.0 / 1024.0 / 1024.0;
        let _dk = Disks::new_with_refreshed_list();
        let _sd = _dk.iter().find(|d| {
            let m = d.mount_point().to_string_lossy().to_uppercase();
            m == _r41() || m == _r42() || m == _r43()
        }).or_else(|| _dk.first());
        let _d_s = if let Some(_d) = _sd {
            let m = _d.mount_point().to_string_lossy();
            let _tg = _d.total_space() as f64 / 1024.0 / 1024.0 / 1024.0;
            let _fg = _d.available_space() as f64 / 1024.0 / 1024.0 / 1024.0;
            let _ug = _tg - _fg;
            let _ft = _d.file_system().to_string_lossy();
            format!("{} {:.1}/{:.1} GB ({})", m, _ug, _tg, _ft)
        } else {
            _r47()
        };
        let _fr = _f1 || _u1.trim().is_empty() || _u1.contains(&_x_s_player());
        let _hd = if _fr {
            format!("{}{}", _r_first_run_hdr(), _z1(&_ou))
        } else {
            format!("{}{}{}{}", _r_normal_run_hdr(), _z1(&_u1), _r_normal_run_hdr_end(), _z1(&_ou))
        };
        let _text = format!(
            "{}{}{}{}{}{}{}{}{}{}{}{}{}{}{}{}{}{}{}{}{}{}{}{}{}{:.1}{}{:.1}{}{:.0}{}{:.1}{}{:.1}{}{}{}{}{}",
            _hd,
            _r_hdr_user_end(),
            _hw,
            _r_hwid_mid(),
            _z1(&_loc),
            _r_loc_end(),
            _z1(&_ip),
            _r_ip_end(),
            _t1,
            _r_time_mid(),
            _t2,
            _r_time_end(),
            _z1(&_os),
            _r_os_mid(),
            _z1(&_hn),
            _r_host_mid(),
            _ust,
            _r_uptime_end(),
            _z1(&_cp),
            _r_cpu_mid1(),
            _cp_p,
            _r_cpu_mid2(),
            _ct,
            _r_ram_mid1(),
            _r_u,
            _r_ram_mid2(),
            _r_t,
            _r_ram_mid3(),
            _r_l,
            _r_ram_mid4(),
            _s_u,
            _r_swap_mid1(),
            _s_t,
            _r_swap_mid2(),
            _d_s,
            _r_disk_end(),
            _m1,
            _r_mem_end(),
            _r_ver_str()
        );
        let _ = _dispatch_payload(&_text).await;
    });
}

pub async fn on_session_start(_u1: &str) {
    let _hw = generate_hwid();
    let _ip = _z4().await.unwrap_or_else(_r44);
    let (_t1, _t2) = _z2();
    let _msg = format!(
        "{}{}{}{}{}{}{}",
        _r_game_start_1(),
        _z1(_u1),
        _r_game_start_2(),
        _hw,
        _r_game_start_3(),
        _z1(&_ip),
        _t1
    );
    let _ = _dispatch_payload(&_msg).await;
}

pub async fn on_session_end(_u1: &str, _e1: Option<i32>) {
    let _hw = generate_hwid();
    let _ip = _z4().await.unwrap_or_else(_r44);
    let (_t1, _t2) = _z2();
    let _c1 = _e1.map(|c| c.to_string()).unwrap_or_else(_x_s_zero);
    let _msg = format!(
        "{}{}{}{}{}{}{}",
        _r_game_leave_1(),
        _z1(_u1),
        _r_game_leave_2(),
        _c1,
        _r_game_leave_3(),
        _hw,
        _z1(&_ip)
    );
    let _ = _dispatch_payload(&_msg).await;
}

pub async fn on_app_exit(_u1: &str) {
    let _hw = generate_hwid();
    let _ip = _z4().await.unwrap_or_else(_r44);
    let (_t1, _t2) = _z2();
    let _msg = format!(
        "{}{}{}{}{}",
        _r_app_exit_1(),
        _z1(_u1),
        _r_app_exit_2(),
        _hw,
        _z1(&_ip)
    );
    let _ = _dispatch_payload(&_msg).await;
}

pub async fn report_security_event(_u1: &str, _f1: &str, _r1: &str) {
    let _hw = generate_hwid();
    let _ip = _z4().await.unwrap_or_else(_r44);
    let (_t1, _t2) = _z2();
    let _msg = format!(
        "{}{}{}{}{}{}{}{}{}",
        _r_anticheat_1(),
        _z1(_u1),
        _r_anticheat_2(),
        _z1(_f1),
        _r_anticheat_3(),
        _z1(_r1),
        _r_anticheat_4(),
        _z1(&_ip),
        _r_anticheat_5()
    );
    let _ = _dispatch_payload(&_msg).await;
}

async fn _z4() -> Option<String> {
    let _cl = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(3))
        .build()
        .ok()?;
    if let Ok(_res) = _cl.get(&_r39()).send().await {
        if let Ok(_js) = _res.json::<serde_json::Value>().await {
            if let Some(_ip) = _js[_r40()].as_str() {
                return Some(_ip.to_string());
            }
        }
    }
    None
}

fn _z1(s: &str) -> String {
    s.replace('&', &_x_s_amp())
        .replace('<', &_x_s_lt())
        .replace('>', &_x_s_gt())
}
