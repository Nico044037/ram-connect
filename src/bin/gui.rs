use eframe::egui;
use ram_connect_poc::{compute::ComputeDevice, remote_memory::{PoolStatus, RamClient}};
use std::{
    collections::HashMap,
    net::UdpSocket,
    process::Command,
    sync::mpsc::{self, Receiver, Sender},
    thread,
    time::{Duration, Instant},
};

const PORT: u16 = 8765;
const DISCOVERY_REQUEST: &[u8] = b"RAMCONNECT_DISCOVER_V1";

struct Node {
    endpoint: String,
    client: RamClient,
    status: PoolStatus,
    last_seen: Instant,
    error: Option<String>,
    compute_devices: Vec<ComputeDevice>,
}

struct DiscoveryRecord {
    endpoint: String,
    status: PoolStatus,
}

struct RamConnectApp {
    runtime: tokio::runtime::Runtime,
    nodes: HashMap<String, Node>,
    selected: Option<String>,
    receiver: Receiver<DiscoveryRecord>,
    notice: String,
    notice_until: Instant,
    allocation_mib: String,
    api_open: bool,
    local_daemon_message: String,
}

fn start_discovery(sender: Sender<DiscoveryRecord>) {
    thread::Builder::new()
        .name("ramconnect-discovery".into())
        .spawn(move || {
            let socket = match UdpSocket::bind("0.0.0.0:0") {
                Ok(socket) => socket,
                Err(error) => {
                    eprintln!("RAM Connect discovery socket: {error}");
                    return;
                }
            };
            let _ = socket.set_broadcast(true);
            let _ = socket.set_read_timeout(Some(Duration::from_millis(900)));
            let mut buffer = [0u8; 8192];
            loop {
                let _ = socket.send_to(DISCOVERY_REQUEST, format!("255.255.255.255:{PORT}"));
                let deadline = Instant::now() + Duration::from_secs(2);
                while Instant::now() < deadline {
                    match socket.recv_from(&mut buffer) {
                        Ok((length, source)) => {
                            let status = match serde_json::from_slice::<PoolStatus>(&buffer[..length]) {
                                Ok(status) => status,
                                Err(_) => continue,
                            };
                            let endpoint = format!("http://{}:{PORT}", source.ip());
                            if let Ok(client) = RamClient::new(endpoint.clone(), "") {
                                let _ = client;
                                if sender.send(DiscoveryRecord { endpoint, status }).is_err() {
                                    return;
                                }
                            }
                        }
                        Err(error)
                            if error.kind() == std::io::ErrorKind::WouldBlock
                                || error.kind() == std::io::ErrorKind::TimedOut => break,
                        Err(_) => break,
                    }
                }
                thread::sleep(Duration::from_secs(2));
            }
        })
        .expect("start LAN discovery thread");
}

fn start_local_daemon() -> String {
    let executable = match std::env::current_exe() {
        Ok(path) => path,
        Err(error) => return format!("Could not locate application executable: {error}"),
    };
    let name = if cfg!(windows) { "ramd.exe" } else { "ramd" };
    let daemon = executable.with_file_name(name);
    if !daemon.exists() {
        return format!("Local daemon not found beside GUI (expected {}). Build all binaries to enable auto-start.", daemon.display());
    }
    match Command::new(daemon).spawn() {
        Ok(_) => "Local RAM service started.".into(),
        Err(error) => format!("Could not start local RAM service: {error}"),
    }
}

impl Default for RamConnectApp {
    fn default() -> Self {
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .build()
            .expect("Tokio runtime");
        let (sender, receiver) = mpsc::channel();
        start_discovery(sender);
        let local_daemon_message = start_local_daemon();
        Self {
            runtime,
            nodes: HashMap::new(),
            selected: None,
            receiver,
            notice: "Searching for RAM Connect nodes on this local network…".into(),
            notice_until: Instant::now() + Duration::from_secs(8),
            allocation_mib: "64".into(),
            api_open: false,
            local_daemon_message,
        }
    }
}

impl RamConnectApp {
    fn set_notice(&mut self, message: String) {
        self.notice = message;
        self.notice_until = Instant::now() + Duration::from_secs(8);
    }

    fn process_discovery(&mut self) {
        while let Ok(record) = self.receiver.try_recv() {
            let id = record.status.node_id.clone();
            let is_new = self.nodes.get(&id)
                .map(|node| node.last_seen.elapsed() > Duration::from_secs(8))
                .unwrap_or(true);
            if let Ok(client) = RamClient::new(record.endpoint.clone(), "") {
                let notification = {
                    let entry = self.nodes.entry(id.clone()).or_insert_with(|| Node {
                        endpoint: record.endpoint.clone(),
                        client: client.clone(),
                        status: record.status.clone(),
                        last_seen: Instant::now(),
                        error: None,
                        compute_devices: Vec::new(),
                    });
                    entry.endpoint = record.endpoint;
                    entry.client = client;
                    entry.status = record.status;
                    entry.last_seen = Instant::now();
                    entry.error = None;
                    if is_new {
                        Some(format!(
                            "New node connected: {} — {:.1} GiB RAM",
                            entry.status.node_name,
                            entry.status.total_memory_bytes as f64 / 1073741824.0
                        ))
                    } else { None }
                };
                if let Some(message) = notification {
                    self.selected = Some(id);
                    self.set_notice(message);
                }
            }
        }
    }

    fn refresh_selected(&mut self) {
        let Some(id) = self.selected.clone() else { return };
        if let Some(node) = self.nodes.get_mut(&id) {
            match self.runtime.block_on(node.client.status()) {
                Ok(status) => {
                    node.status = status;
                    node.last_seen = Instant::now();
                    node.error = None;
                    match self.runtime.block_on(node.client.compute_devices()) {
                        Ok(devices) => node.compute_devices = devices,
                        Err(error) => node.error = Some(format!("Compute inventory: {error}")),
                    }
                }
                Err(error) => node.error = Some(error.to_string()),
            }
        }
    }

    fn toggle_selected(&mut self) {
        let Some(id) = self.selected.clone() else { return };
        let outcome = if let Some(node) = self.nodes.get_mut(&id) {
            let new_state = !node.status.accepting_allocations;
            let name = node.status.node_name.clone();
            match self.runtime.block_on(node.client.set_accepting(new_state)) {
                Ok(()) => {
                    node.status.accepting_allocations = new_state;
                    Some((new_state, name))
                }
                Err(error) => {
                    node.error = Some(error.to_string());
                    None
                }
            }
        } else { None };
        if let Some((enabled, name)) = outcome {
            self.set_notice(if enabled {
                format!("{name} is accepting new allocations again.")
            } else {
                format!("{name} disabled: no new allocations will be placed here.")
            });
        }
    }

    fn allocate_selected(&mut self) {
        let Some(id) = self.selected.clone() else { return };
        let mib = match self.allocation_mib.trim().parse::<usize>() {
            Ok(value) if value > 0 => value,
            _ => {
                self.set_notice("Enter a valid allocation size in MiB.".into());
                return;
            }
        };
        let Some(bytes) = mib.checked_mul(1024 * 1024) else {
            self.set_notice("Allocation size is too large.".into());
            return;
        };
        let outcome = if let Some(node) = self.nodes.get_mut(&id) {
            let name = node.status.node_name.clone();
            match self.runtime.block_on(node.client.allocate(bytes)) {
                Ok(allocation) => Some((name, allocation.id)),
                Err(error) => {
                    node.error = Some(error.to_string());
                    None
                }
            }
        } else { None };
        if let Some((name, allocation_id)) = outcome {
            self.set_notice(format!("Allocated {} MiB on {} (ID {}).", mib, name, allocation_id));
            self.refresh_selected();
        }
    }
}

impl eframe::App for RamConnectApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.process_discovery();
        ctx.set_visuals(egui::Visuals::dark());

        egui::TopBottomPanel::top("header").show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.heading("RAM CONNECT");
                ui.label("LAN memory network");
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(format!("{} nodes discovered", self.nodes.len()));
                });
            });
            if Instant::now() < self.notice_until {
                ui.colored_label(egui::Color32::LIGHT_GREEN, format!("● {}", self.notice));
            }
        });

        egui::CentralPanel::default().show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.heading("Network nodes");
                if ui.button("Refresh selected").clicked() {
                    self.refresh_selected();
                }
                if ui.button("API explorer").clicked() {
                    self.api_open = !self.api_open;
                }
            });

            let mut ordered: Vec<String> = self.nodes.keys().cloned().collect();
            ordered.sort();
            egui::Grid::new("nodes_grid").striped(true).show(ui, |ui| {
                ui.strong("Node");
                ui.strong("State");
                ui.strong("Total RAM");
                ui.strong("Available RAM");
                ui.strong("RAM Connect pool");
                ui.strong("Allocated");
                ui.end_row();
                for id in &ordered {
                    let node = &self.nodes[id];
                    let selected = self.selected.as_ref() == Some(id);
                    if ui.selectable_label(selected, &node.status.node_name).clicked() {
                        self.selected = Some(id.clone());
                    }
                    let online = node.last_seen.elapsed() <= Duration::from_secs(8);
                    ui.label(if !online { "● Offline" } else if node.status.accepting_allocations { "● Enabled" } else { "○ Disabled" });
                    ui.label(format!("{:.2} GiB", node.status.total_memory_bytes as f64 / 1073741824.0));
                    ui.label(format!("{:.2} GiB", node.status.available_memory_bytes as f64 / 1073741824.0));
                    ui.label(format!("{:.2} GiB", node.status.max_pool_bytes as f64 / 1073741824.0));
                    ui.label(format!("{:.2} GiB", node.status.allocated_bytes as f64 / 1073741824.0));
                    ui.end_row();
                }
            });

            ui.separator();
            let selected_snapshot = self.selected.as_ref().and_then(|id| self.nodes.get(id)).map(|node| {
                (
                    node.status.node_name.clone(),
                    node.endpoint.clone(),
                    node.last_seen.elapsed().as_secs(),
                    node.error.clone(),
                    node.status.accepting_allocations,
                    node.compute_devices.clone(),
                )
            });
            if let Some((name, endpoint, last_seen, error, accepting, compute_devices)) = selected_snapshot {
                ui.heading(format!("Selected node: {name}"));
                ui.label(format!("Endpoint: {endpoint}"));
                ui.label(format!("Last discovered: {last_seen} seconds ago"));
                if let Some(error) = error {
                    ui.colored_label(egui::Color32::LIGHT_RED, error);
                }
                let online = self.selected.as_ref()
                    .and_then(|id| self.nodes.get(id))
                    .map(|node| node.last_seen.elapsed() <= Duration::from_secs(8))
                    .unwrap_or(false);
                let mut toggle = false;
                let mut allocate = false;
                ui.horizontal(|ui| {
                    if ui.add_enabled(online, egui::Button::new(if accepting { "Disable node" } else { "Enable node" })).clicked() {
                        toggle = true;
                    }
                    ui.add(egui::TextEdit::singleline(&mut self.allocation_mib).desired_width(80.0));
                    ui.label("MiB");
                    if ui.add_enabled(online && accepting, egui::Button::new("Allocate on this node")).clicked() {
                        allocate = true;
                    }
                });
                if toggle { self.toggle_selected(); }
                if allocate { self.allocate_selected(); }
                ui.collapsing("Compute devices (inventory only)", |ui| {
                    if compute_devices.is_empty() {
                        ui.label("No compute inventory loaded yet. Select Refresh selected.");
                    } else {
                        egui::Grid::new("compute_devices_grid").striped(true).show(ui, |ui| {
                            ui.strong("Device"); ui.strong("Type"); ui.strong("Backend"); ui.strong("Execution"); ui.end_row();
                            for device in &compute_devices {
                                ui.label(&device.name);
                                ui.label(&device.device_type);
                                ui.label(&device.backend);
                                ui.label(&device.execution_status);
                                ui.end_row();
                            }
                        });
                    }
                });
                ui.small("Disabling a node prevents new allocations. Existing allocations are kept and remain readable until freed or the node goes offline. Nodes not heard from for 8 seconds are marked offline.");
            } else {
                ui.label("No nodes discovered yet. Make sure the PCs are on the same local network and allow RAM Connect on the private-network firewall profile.");
            }

            if self.api_open {
                ui.separator();
                ui.heading("RAM Connect API");
                ui.label("Each node exposes its API on its private LAN IP, TCP port 8765. Discovery uses UDP port 8765.");
                egui::Grid::new("api_grid").striped(true).show(ui, |ui| {
                    ui.strong("Method"); ui.strong("Path"); ui.strong("Purpose"); ui.end_row();
                    ui.label("GET"); ui.monospace("/v1/status"); ui.label("Node and memory statistics"); ui.end_row();
                    ui.label("GET"); ui.monospace("/v1/compute/devices"); ui.label("GPU/compute adapter inventory (detection only)"); ui.end_row();
                    ui.label("POST"); ui.monospace("/v1/compute/vector-add"); ui.label("Bounded native CPU compute job (max 32000 values)"); ui.end_row();
                    ui.label("POST"); ui.monospace("/v1/node/accepting"); ui.label("Enable/disable new allocations"); ui.end_row();
                    ui.label("POST"); ui.monospace("/v1/allocations"); ui.label("Allocate remote memory"); ui.end_row();
                    ui.label("PUT"); ui.monospace("/v1/allocations/{id}/{offset}"); ui.label("Write up to 1 MiB"); ui.end_row();
                    ui.label("GET"); ui.monospace("/v1/allocations/{id}/{offset}?length=N"); ui.label("Read up to 1 MiB"); ui.end_row();
                    ui.label("DELETE"); ui.monospace("/v1/allocations/{id}"); ui.label("Release allocation"); ui.end_row();
                });
                ui.small("The API is unauthenticated by design and is intended only for a trusted private LAN. Any device on that LAN can access it. Never forward port 8765 to the internet.");
            }

            ui.separator();
            ui.small(&self.local_daemon_message);
        });

        ctx.request_repaint_after(Duration::from_millis(500));
    }
}

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1180.0, 820.0])
            .with_min_inner_size([820.0, 600.0]),
        ..Default::default()
    };
    eframe::run_native("RAM Connect", options, Box::new(|_cc| Box::new(RamConnectApp::default())))
}
