//! Capability reporting for OS-managed paging integration.
#[derive(Debug, Clone)]
pub struct SystemMemoryCapability {
    pub operating_system: &'static str,
    pub remote_paging_supported: bool,
    pub explanation: &'static str,
}
pub fn capability() -> SystemMemoryCapability {
    #[cfg(target_os = "linux")]
    { return SystemMemoryCapability { operating_system: "Linux", remote_paging_supported: false,
      explanation: "Remote paging is not implemented. zram is compressed local RAM, not remote RAM. A safe remote swap backend requires a dedicated kernel/block-device design and recovery testing." }; }
    #[cfg(target_os = "windows")]
    { return SystemMemoryCapability { operating_system: "Windows", remote_paging_supported: false,
      explanation: "Remote paging is not implemented. Windows system paging is controlled by the memory manager; a supported kernel driver and signed-driver deployment would be required." }; }
    #[cfg(target_os = "macos")]
    { return SystemMemoryCapability { operating_system: "macOS", remote_paging_supported: false,
      explanation: "Remote paging is not implemented. macOS owns its swap subsystem and does not provide a supported user-space remote-RAM swap interface." }; }
    #[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
    { return SystemMemoryCapability { operating_system: "unknown", remote_paging_supported: false,
      explanation: "This operating system has no RAM Connect system-paging backend." }; }
}
