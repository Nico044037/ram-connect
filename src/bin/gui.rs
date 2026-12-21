use eframe::egui;
use ram_connect_poc::remote_memory::{PoolStatus, RamClient};
use std::time::Duration;

struct AllocationRow { id: String, size_bytes: usize }
struct Node {
    name: String,
    url: String,
    token: String,
    client: Option<RamClient>,
    status: Option<PoolStatus>,
    allocations: Vec<AllocationRow>,
    error: Option<String>,
}
impl Default for Node {
    fn default() -> Self {
        Self { name: "RAM node 1".into(), url: "http://127.0.0.1:8765".into(),
            token: String::new(), client: None, status: None, allocations: Vec::new(), error: None }
    }
}
struct RamConnectApp {
    runtime: tokio::runtime::Runtime,
    nodes: Vec<Node>,
    selected_node: usize,
    allocation_mib: String,
    notice: String,
}
impl Default for RamConnectApp {
    fn default() -> Self {
        Self {
            runtime: tokio::runtime::Builder::new_current_thread().enable_all().build().expect("Tokio runtime"),
            nodes: vec![Node::default()], selected_node: 0,
            allocation_mib: "64".into(), notice: "Connect to a RAM Connect node to begin.".into(),
        }
    }
}
impl RamConnectApp {
    fn connect(&mut self, index: usize) {
        let node = &mut self.nodes[index];
        match RamClient::new(node.url.trim(), node.token.clone()) {
            Ok(client) => {
                match self.runtime.block_on(client.status()) {
                    Ok(status) => {
                        node.status = Some(status); node.client = Some(client); node.error = None;
                        self.notice = format!("Connected to {}.", node.name);
                    }
                    Err(e) => { node.client = None; node.status = None; node.error = Some(e.to_string()); }
                }
            }
            Err(e) => node.error = Some(e.to_string()),
        }
    }
    fn refresh(&mut self, index: usize) {
        let result = self.nodes[index].client.as_ref()
            .map(|c| self.runtime.block_on(c.status()));
        match result {
            Some(Ok(status)) => { self.nodes[index].status = Some(status); self.nodes[index].error = None; }
            Some(Err(e)) => self.nodes[index].error = Some(e.to_string()),
            None => self.nodes[index].error = Some("Connect to this node first.".into()),
        }
    }
    fn allocate(&mut self, index: usize) {
        let mib = match self.allocation_mib.trim().parse::<usize>() {
            Ok(v) if v > 0 => v,
            _ => { self.notice = "Enter a valid allocation size in MiB.".into(); return; }
        };
        let bytes = match mib.checked_mul(1024 * 1024) {
            Some(v) => v, None => { self.notice = "Allocation size is too large.".into(); return; }
        };
        let result = self.nodes[index].client.as_ref()
            .map(|c| self.runtime.block_on(c.allocate(bytes)));
        match result {
            Some(Ok(a)) => {
                self.nodes[index].allocations.push(AllocationRow { id: a.id, size_bytes: a.size_bytes });
                self.refresh(index);
                self.notice = format!("Allocated {} MiB on {}.", mib, self.nodes[index].name);
            }
            Some(Err(e)) => self.nodes[index].error = Some(e.to_string()),
            None => self.nodes[index].error = Some("Connect to this node first.".into()),
        }
    }
    fn free(&mut self, index: usize, allocation_index: usize) {
        let id = self.nodes[index].allocations[allocation_index].id.clone();
        let result = self.nodes[index].client.as_ref().map(|c| self.runtime.block_on(c.free(&id)));
        match result {
            Some(Ok(())) => {
                self.nodes[index].allocations.remove(allocation_index);
                self.refresh(index);
                self.notice = "Allocation released.".into();
            }
            Some(Err(e)) => self.nodes[index].error = Some(e.to_string()),
            None => self.nodes[index].error = Some("Node is not connected.".into()),
        }
    }
}
impl eframe::App for RamConnectApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        ctx.set_visuals(egui::Visuals::dark());
        egui::TopBottomPanel::top("header").show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.heading("RAM CONNECT");
                ui.label("  Remote memory manager");
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label("Native Rust");
                });
            });
        });
        egui::CentralPanel::default().show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.heading("Memory nodes");
                if ui.button("+ Add node").clicked() {
                    let n = self.nodes.len() + 1;
                    self.nodes.push(Node { name: format!("RAM node {}", n), ..Node::default() });
                    self.selected_node = self.nodes.len() - 1;
                }
            });
            ui.horizontal_wrapped(|ui| {
                for (i, node) in self.nodes.iter().enumerate() {
                    let label = if node.client.is_some() { format!("● {}", node.name) } else { format!("○ {}", node.name) };
                    if ui.selectable_label(self.selected_node == i, label).clicked() { self.selected_node = i; }
                }
            });
            ui.separator();
            let index = self.selected_node.min(self.nodes.len() - 1);
            let mut do_connect = false;
            let mut do_refresh = false;
            let mut do_allocate = false;
            let mut do_free: Option<usize> = None;
            {
                let node = &mut self.nodes[index];
                ui.heading("Connection");
                ui.horizontal(|ui| { ui.label("Name"); ui.text_edit_singleline(&mut node.name); });
                ui.horizontal(|ui| { ui.label("Endpoint"); ui.text_edit_singleline(&mut node.url); });
                ui.horizontal(|ui| {
                    ui.label("Bearer token");
                    ui.add(egui::TextEdit::singleline(&mut node.token).password(true).desired_width(300.0));
                });
                ui.horizontal(|ui| {
                    if ui.button("Connect").clicked() { do_connect = true; }
                    if ui.button("Refresh status").clicked() { do_refresh = true; }
                    if ui.button("Disconnect").clicked() { node.client = None; node.status = None; }
                });
                if let Some(err) = &node.error { ui.colored_label(egui::Color32::LIGHT_RED, err); }
                ui.separator();
                ui.heading("Pool status");
                if let Some(s) = &node.status {
                    let free = s.max_pool_bytes.saturating_sub(s.allocated_bytes);
                    ui.horizontal(|ui| {
                        ui.label(format!("Allocated: {:.1} MiB", s.allocated_bytes as f64 / 1048576.0));
                        ui.label(format!("Available: {:.1} MiB", free as f64 / 1048576.0));
                        ui.label(format!("Pool limit: {:.1} MiB", s.max_pool_bytes as f64 / 1048576.0));
                    });
                    let fraction = if s.max_pool_bytes == 0 { 0.0 } else { s.allocated_bytes as f32 / s.max_pool_bytes as f32 };
                    ui.add(egui::ProgressBar::new(fraction.clamp(0.0, 1.0)).show_percentage().desired_width(ui.available_width()));
                    ui.label(format!("Active allocations: {}", s.allocation_count));
                } else { ui.label("Not connected."); }
                ui.separator();
                ui.heading("Allocate remote memory");
                ui.horizontal(|ui| {
                    ui.add(egui::TextEdit::singleline(&mut self.allocation_mib).desired_width(90.0));
                    ui.label("MiB");
                    if ui.button("Allocate").clicked() { do_allocate = true; }
                });
                ui.separator();
                ui.heading("Allocations");
                if node.allocations.is_empty() { ui.label("No allocations created by this GUI session."); }
                egui::Grid::new("allocations").striped(true).show(ui, |ui| {
                    ui.strong("Allocation ID"); ui.strong("Size"); ui.strong("Action"); ui.end_row();
                    for (i, a) in node.allocations.iter().enumerate() {
                        ui.label(&a.id);
                        ui.label(format!("{:.2} MiB", a.size_bytes as f64 / 1048576.0));
                        if ui.button("Free").clicked() { do_free = Some(i); }
                        ui.end_row();
                    }
                });
            }
            if do_connect { self.connect(index); }
            if do_refresh { self.refresh(index); }
            if do_allocate { self.allocate(index); }
            if let Some(i) = do_free { self.free(index, i); }
            ui.separator();
            ui.label(&self.notice);
            ui.add_space(8.0);
            ui.small("Apps must explicitly use the RAM Connect API. This GUI manages remote allocations; it does not inject RAM into arbitrary processes. Use HTTPS or an SSH tunnel for remote nodes. Tokens are held in memory only and are not saved.");
        });
        ctx.request_repaint_after(Duration::from_secs(2));
    }
}
fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_inner_size([1000.0, 760.0]).with_min_inner_size([760.0, 560.0]),
        ..Default::default()
    };
    eframe::run_native("RAM Connect", options, Box::new(|_cc| Box::new(RamConnectApp::default())))
}
