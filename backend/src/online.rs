//! Whether Windows says the internet can be reached.

use windows_sys::Win32::{
    NetworkManagement::IpHelper::GetNetworkConnectivityHint,
    Networking::WinSock::{NetworkConnectivityLevelHintLocalAccess, NetworkConnectivityLevelHintNone, NL_NETWORK_CONNECTIVITY_HINT},
};

/// Offline only when Windows is sure of it: not knowing counts as online.
pub fn online() -> bool {
    // SAFETY: the structure is plain data and a valid out-pointer.
    unsafe {
        let mut hint: NL_NETWORK_CONNECTIVITY_HINT = std::mem::zeroed();
        if GetNetworkConnectivityHint(&mut hint) != 0 {
            return true;
        }
        hint.ConnectivityLevel != NetworkConnectivityLevelHintNone && hint.ConnectivityLevel != NetworkConnectivityLevelHintLocalAccess
    }
}
