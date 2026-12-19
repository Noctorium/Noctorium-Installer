//! The installer as a window.
//!
//! Immediate mode, which suits this exactly: the whole interface is a function of how far the install has
//! got, and "how far" arrives as messages from the thread doing the work. There is no widget tree to keep
//! in step with a download, and nothing to forget to update.
//!
//! The colours are Noctorium's own Dusk theme, so the thing that installs the player looks like the
//! player. Pure black would be the Night theme and is too hard an edge for a small window.

use eframe::egui;
use noctorium_installer::fetch::Fetched;
use noctorium_installer::flow::{
    self, Format, Found, Offer, OnDisk, Options, Plan, Product, Products, Step,
};
use noctorium_installer::github::Problem;
use noctorium_installer::install::{Action, Method};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::Arc;

#[cfg(test)]
mod offscreen;

/// The mark, decoded by the build script into raw pixels.
const MARK: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/mark.rgba"));
include!(concat!(env!("OUT_DIR"), "/mark.rs"));
const MARK_CLASSIC: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/mark-classic.rgba"));

const BACKGROUND: egui::Color32 = egui::Color32::from_rgb(0x0D, 0x0B, 0x12);
const CARD: egui::Color32 = egui::Color32::from_rgb(0x1D, 0x18, 0x26);
const TEXT: egui::Color32 = egui::Color32::from_rgb(0xF3, 0xF1, 0xF8);
const SUBTEXT: egui::Color32 = egui::Color32::from_rgb(0xC9, 0xC2, 0xD6);
const ACCENT: egui::Color32 = egui::Color32::from_rgb(0xB4, 0x7C, 0xFF);
/// Writing on the accent. The accent is a pale violet, so what sits on it has to be dark.
const ON_ACCENT: egui::Color32 = egui::Color32::from_rgb(0x1A, 0x14, 0x25);
/// The website's deep violet, for the glows: a light that is not quite there.
const PRIMARY: egui::Color32 = egui::Color32::from_rgb(0x73, 0x2E, 0xEA);
/// The cards things are grouped on, a step up from the night behind them.
const PANEL: egui::Color32 = egui::Color32::from_rgb(0x16, 0x12, 0x1E);
const BORDER: egui::Color32 = egui::Color32::from_rgb(0x2A, 0x23, 0x36);
/// Done, and good: the one colour here that is not a violet.
const MINT: egui::Color32 = egui::Color32::from_rgb(0x7E, 0xE0, 0xB5);
const PINK: egui::Color32 = egui::Color32::from_rgb(0xFF, 0x8A, 0xD8);
const GOLD: egui::Color32 = egui::Color32::from_rgb(0xFF, 0xD1, 0x6B);
/// How long a new stage takes to fade in, in seconds.
const FADE: f64 = 0.35;

/// What the window says while it waits on something it cannot show a bar for, turn and turn about.
const QUIPS: [&str; 6] = [
    "Warming up the speakers…",
    "Untangling the headphone cable…",
    "Tuning the last string…",
    "Dimming the lights…",
    "Dusting off the vinyl…",
    "Finding the perfect volume…",
];

/// The window's size. Taller on Linux, which has a row for choosing the format; the content scrolls if a
/// release ever has more to say than fits.
const SIZE: [f32; 2] = [470.0, if cfg!(windows) { 640.0 } else { 690.0 }];

/// Opens the window and returns whether everything that was chosen ended up installed.
///
/// The error is only ever "no window could be opened" -- everything that can go wrong with an install is
/// shown in the window itself, where the person who asked for it is looking.
pub fn run() -> Result<bool, String> {
    let installed = Arc::new(AtomicBool::new(false));
    let flag = installed.clone();

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size(SIZE)
            .with_resizable(false)
            .with_title("Install Noctorium")
            .with_icon(egui::IconData {
                rgba: MARK.to_vec(),
                width: MARK_SIDE as u32,
                height: MARK_SIDE as u32,
            }),
        ..Default::default()
    };

    eframe::run_native(
        "Noctorium installer",
        options,
        Box::new(move |cc| {
            let mut gui = Gui::new(&cc.egui_ctx, flag);
            gui.look(&cc.egui_ctx);
            Ok(Box::new(gui))
        }),
    )
    .map_err(|e| e.to_string())?;

    Ok(installed.load(Ordering::Relaxed))
}

/// What the working thread has to say for itself.
enum Message {
    Found(Box<Found>),
    Progress(Step),
    Finished(Result<(), Problem>),
}

/// Where the install has got to, which is the whole of what the window draws.
enum Stage {
    Looking,
    Ready(Box<Choosing>),
    /// Downloading and installing, a row for each product, and then how each of them ended.
    Working(Box<Working>),
    /// Something stopped the install before any product was started on: no network, no release, or
    /// Noctorium open.
    Failed(String),
}

/// What somebody chose, kept apart from what was found so that trying again after a failure starts from
/// the same choice rather than from the defaults.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Wanted {
    desktop: bool,
    cli: bool,
    stats: bool,
    rust: bool,
    song_find: bool,
    electron: bool,
    tauri: bool,
    gtk: bool,
    winui: bool,
    /// The .msi's own wizard, for choosing the folder. Windows only.
    wizard: bool,
}

impl Default for Wanted {
    fn default() -> Self {
        Wanted {
            desktop: true,
            cli: false,
            stats: false,
            rust: false,
            song_find: false,
            electron: false,
            tauri: false,
            gtk: false,
            winui: false,
            wizard: false,
        }
    }
}

impl Wanted {
    fn products(&self) -> Option<Products> {
        Products::from_choice(
            self.desktop,
            self.cli,
            self.stats,
            self.rust,
            self.song_find,
            self.electron,
            self.tauri,
            self.gtk,
            self.winui,
        )
    }
}

/// What was found, what has been chosen, and what that comes to.
///
/// The plan is remade from what was found whenever the choice changes, which asks GitHub nothing: the
/// release and its checksums were fetched once, when the window opened.
struct Choosing {
    found: Found,
    /// The ways this machine can install Noctorium. One on Windows; on Linux the distribution's package,
    /// the AppImage and the Flatpak, each saying whether this release has it.
    offers: Vec<Offer>,
    chosen: usize,
    wanted: Wanted,
    /// The Noctorium CLI's download, or nothing when this release has none for this machine.
    cli_size: Option<u64>,
    /// Noctorium Stats' download, or nothing when this release has none for this machine.
    stats_size: Option<u64>,
    /// Noctorium Rust's download, or nothing when this release has none for this machine.
    rust_size: Option<u64>,
    /// Noctorium Song Find's download, or nothing when this release has none for this machine.
    song_find_size: Option<u64>,
    /// Noctorium Electron's, Tauri's, GTK's and WinUI's downloads, likewise.
    electron_size: Option<u64>,
    tauri_size: Option<u64>,
    gtk_size: Option<u64>,
    winui_size: Option<u64>,
    plan: Result<Plan, String>,
}

impl Choosing {
    fn new(found: Found, wanted: Wanted) -> Choosing {
        let offers = flow::offers(&found);
        let chosen = offers.iter().position(|o| o.recommended).unwrap_or(0);
        let cli_size = flow::cli_asset(&found).map(|a| a.size);
        let stats_size = flow::stats_asset(&found).map(|a| a.size);
        let rust_size = flow::rust_asset(&found).map(|a| a.size);
        let song_find_size = flow::song_find_asset(&found).map(|a| a.size);
        let electron_size = flow::electron_asset(&found).map(|a| a.size);
        let tauri_size = flow::tauri_asset(&found).map(|a| a.size);
        let gtk_size = flow::gtk_asset(&found).map(|a| a.size);
        let winui_size = flow::winui_asset(&found).map(|a| a.size);
        let mut choosing = Choosing {
            found,
            offers,
            chosen,
            wanted: Wanted {
                cli: wanted.cli && cli_size.is_some(),
                stats: wanted.stats && stats_size.is_some(),
                rust: wanted.rust && rust_size.is_some(),
                song_find: wanted.song_find && song_find_size.is_some(),
                electron: wanted.electron && electron_size.is_some(),
                tauri: wanted.tauri && tauri_size.is_some(),
                gtk: wanted.gtk && gtk_size.is_some(),
                winui: wanted.winui && winui_size.is_some(),
                ..wanted
            },
            cli_size,
            stats_size,
            rust_size,
            song_find_size,
            electron_size,
            tauri_size,
            gtk_size,
            winui_size,
            plan: Err(String::new()),
        };
        choosing.replan();
        choosing
    }

    fn replan(&mut self) {
        let Some(products) = self.wanted.products() else {
            self.plan = Err(
                "Choose Noctorium, the Noctorium CLI or Noctorium Stats -- or more than one."
                    .into(),
            );
            return;
        };
        // The recommended one is what auto picks, and is asked for as auto, so it is decided in one
        // place; anything else is asked for by name.
        let format = match self.offers.get(self.chosen) {
            Some(offer) if !offer.recommended => Format::of(offer.method),
            _ => Format::Auto,
        };
        let options = Options {
            products,
            format,
            wizard: self.wanted.wizard && self.wizard_possible(),
            ..Options::default()
        };
        self.plan = flow::plan(&self.found, options).map_err(|problem| problem.to_string());
    }

    /// Whether there is a wizard to offer: Noctorium chosen, on Windows, from an .msi. The setup .exe of
    /// a release with no .msi is nothing but its wizard, and needs no box ticked to get it.
    fn wizard_possible(&self) -> bool {
        self.wanted.desktop
            && self
                .offers
                .get(self.chosen)
                .is_some_and(|o| o.method == Method::WindowsMsi && o.unavailable.is_none())
    }

    fn desktop_size(&self) -> Option<u64> {
        self.offers
            .get(self.chosen)
            .and_then(|o| o.asset.as_ref())
            .map(|a| a.size)
    }
}

/// The install, once it has been started: the plan it was started with, and how far each product is.
struct Working {
    plan: Plan,
    rows: Vec<Row>,
    /// Set when the work has finished, one way or another.
    finished: bool,
}

#[derive(Debug, Clone, PartialEq)]
enum Row {
    Downloading { done: u64, total: u64 },
    Checked(Fetched),
    Installing,
    Installed(Option<String>),
    Failed(String),
}

impl Working {
    fn new(plan: Plan) -> Working {
        let rows = plan
            .items
            .iter()
            .map(|item| Row::Downloading {
                done: match item.on_disk {
                    OnDisk::Part(have) => have,
                    _ => 0,
                },
                total: item.asset.size,
            })
            .collect();
        Working {
            plan,
            rows,
            finished: false,
        }
    }

    fn step(&mut self, step: Step) {
        match step {
            Step::Downloading { item, done, total } => {
                self.rows[item] = Row::Downloading { done, total }
            }
            Step::Verified { item, how } => self.rows[item] = Row::Checked(how),
            Step::Installing { item, .. } => self.rows[item] = Row::Installing,
            Step::Installed { item, note } => self.rows[item] = Row::Installed(note),
            Step::Failed { item, why } => self.rows[item] = Row::Failed(why),
        }
    }

    fn all_installed(&self) -> bool {
        self.rows.iter().all(|row| matches!(row, Row::Installed(_)))
    }

    /// The product being installed right now, if one is.
    fn installing(&self) -> Option<usize> {
        self.rows.iter().position(|row| *row == Row::Installing)
    }
}

struct Gui {
    stage: Stage,
    events: Receiver<Message>,
    sender: Sender<Message>,
    mark: egui::TextureHandle,
    /// The classic winged picture as the window's icon and mark, chosen under the mark.
    // shortcut: for this run only, as the installer keeps no settings; keep it in a file if anyone asks.
    classic: bool,
    wanted: Wanted,
    installed: Arc<AtomicBool>,
    /// Which stage was drawn last, and since when: a new one fades in. Nothing yet means the first,
    /// which is there as the window opens and has nothing to fade in from.
    shown: Option<u8>,
    since: f64,
}

/// A stage, as far as whether it is a different screen goes.
fn screen(stage: &Stage) -> u8 {
    match stage {
        Stage::Looking => 0,
        Stage::Ready(_) => 1,
        Stage::Working(working) if working.finished => 3,
        Stage::Working(_) => 2,
        Stage::Failed(_) => 4,
    }
}

impl Gui {
    fn new(ctx: &egui::Context, installed: Arc<AtomicBool>) -> Self {
        let mut visuals = egui::Visuals::dark();
        visuals.panel_fill = BACKGROUND;
        visuals.window_fill = BACKGROUND;
        // What a progress bar's unfilled half is drawn in, and the inside of a checkbox.
        visuals.extreme_bg_color = CARD;
        visuals.override_text_color = Some(TEXT);
        visuals.selection.bg_fill = ACCENT;
        for widget in [
            &mut visuals.widgets.noninteractive,
            &mut visuals.widgets.inactive,
            &mut visuals.widgets.hovered,
            &mut visuals.widgets.active,
            &mut visuals.widgets.open,
        ] {
            widget.corner_radius = egui::CornerRadius::same(10);
        }
        ctx.set_visuals(visuals);

        let image = egui::ColorImage::from_rgba_unmultiplied([MARK_SIDE, MARK_SIDE], MARK);
        let mark = ctx.load_texture("noctorium-mark", image, egui::TextureOptions::LINEAR);

        let (sender, events) = channel();
        Self {
            stage: Stage::Looking,
            events,
            sender,
            mark,
            classic: false,
            wanted: Wanted::default(),
            installed,
            shown: None,
            since: f64::NEG_INFINITY,
        }
    }

    /// Asks GitHub what there is to install.
    ///
    /// Done on opening rather than behind a button, because knowing what is on offer is the first thing
    /// anybody wants and asking changes nothing on the machine. Also what a failed attempt goes back to.
    fn look(&mut self, ctx: &egui::Context) {
        self.stage = Stage::Looking;
        let sender = self.sender.clone();
        let repaint = ctx.clone();
        std::thread::spawn(move || {
            let message = match flow::look(None) {
                Ok(found) => Message::Found(Box::new(found)),
                Err(problem) => Message::Finished(Err(problem)),
            };
            let _ = sender.send(message);
            repaint.request_repaint();
        });
    }

    /// Starts the downloads and the installs on a thread of their own.
    ///
    /// On this thread it would freeze the window for the length of a three hundred megabyte download,
    /// which looks exactly like a program that has crashed.
    fn begin(&mut self, ctx: &egui::Context, plan: Plan) {
        self.stage = Stage::Working(Box::new(Working::new(plan.clone())));
        let sender = self.sender.clone();
        let repaint = ctx.clone();
        std::thread::spawn(move || {
            let outcome = flow::carry_out(&plan, &mut |step| {
                let _ = sender.send(Message::Progress(step));
                repaint.request_repaint();
            });
            let _ = sender.send(Message::Finished(outcome));
            repaint.request_repaint();
        });
    }

    fn take_messages(&mut self) {
        while let Ok(message) = self.events.try_recv() {
            match (message, &mut self.stage) {
                (Message::Found(found), _) => {
                    self.stage = Stage::Ready(Box::new(Choosing::new(*found, self.wanted)))
                }
                (Message::Progress(step), Stage::Working(working)) => working.step(step),
                (Message::Progress(_), _) => {}
                (Message::Finished(outcome), Stage::Working(working)) => {
                    working.finished = true;
                    let installed = working.all_installed();
                    self.installed.store(installed, Ordering::Relaxed);
                    // A failure no product was told of is one that stopped everything before it began,
                    // and is said on its own rather than under products that never started.
                    let said = working.rows.iter().any(|row| matches!(row, Row::Failed(_)));
                    if let (Err(problem), false) = (outcome, said) {
                        self.stage = Stage::Failed(problem.to_string());
                    }
                }
                (Message::Finished(Err(problem)), _) => {
                    self.stage = Stage::Failed(problem.to_string())
                }
                (Message::Finished(Ok(())), _) => {}
            }
        }
    }

    /// One frame: what has happened since the last, drawn.
    fn frame(&mut self, ctx: &egui::Context) {
        self.take_messages();

        // What to do once the frame is drawn, decided while drawing it: starting a thread in the middle
        // of the closure that is holding the interface would need the borrow checker's permission.
        let mut start: Option<Plan> = None;
        let mut changed: Option<(usize, Wanted)> = None;
        let mut retry = false;
        let mut close = false;

        let now = ctx.input(|i| i.time);
        let key = screen(&self.stage);
        if self.shown != Some(key) {
            if self.shown.is_some() {
                self.since = now;
            }
            self.shown = Some(key);
        }
        let fade = ((now - self.since) / FADE).clamp(0.0, 1.0) as f32;
        let celebrate = matches!(&self.stage, Stage::Working(w) if w.finished && w.all_installed());

        egui::CentralPanel::default().show(ctx, |ui| {
            sky(ui.painter(), ctx.screen_rect(), now, celebrate);
            egui::ScrollArea::vertical()
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    ui.vertical_centered(|ui| {
                        ui.set_max_width(400.0);
                        ui.add_space(8.0);
                        halo(ui, &self.mark, now);
                        ui.label(egui::RichText::new("Noctorium").size(26.0).color(TEXT));
                        let other = if self.classic {
                            "New icon"
                        } else {
                            "Classic icon"
                        };
                        if ui
                            .add(
                                egui::Button::new(egui::RichText::new(other).size(11.0))
                                    .frame(false),
                            )
                            .on_hover_text(
                                "The icon: the new purple drawing, or the classic winged picture",
                            )
                            .clicked()
                        {
                            self.classic = !self.classic;
                            let pixels = if self.classic { MARK_CLASSIC } else { MARK };
                            let image = egui::ColorImage::from_rgba_unmultiplied(
                                [MARK_SIDE, MARK_SIDE],
                                pixels,
                            );
                            self.mark = ctx.load_texture(
                                "noctorium-mark",
                                image,
                                egui::TextureOptions::LINEAR,
                            );
                            ctx.send_viewport_cmd(egui::ViewportCommand::Icon(Some(Arc::new(
                                egui::IconData {
                                    rgba: pixels.to_vec(),
                                    width: MARK_SIDE as u32,
                                    height: MARK_SIDE as u32,
                                },
                            ))));
                        }
                        ui.add_space(14.0);

                        // A new screen rises into place as it fades in, rather than snapping.
                        ui.multiply_opacity(fade);
                        ui.add_space((1.0 - fade) * 12.0);
                        match &self.stage {
                            Stage::Looking => looking(ui, now),
                            Stage::Ready(choosing) => ready(ui, choosing, &mut start, &mut changed),
                            Stage::Working(working) if working.finished => {
                                ended(ui, working, &mut retry, &mut close)
                            }
                            Stage::Working(working) => progress(ui, working, now),
                            Stage::Failed(why) => failed(ui, why, &mut retry, &mut close),
                        }
                        ui.add_space(12.0);
                    });
                });
        });

        if let (Some((chosen, wanted)), Stage::Ready(choosing)) = (changed, &mut self.stage) {
            choosing.chosen = chosen;
            choosing.wanted = wanted;
            self.wanted = wanted;
            choosing.replan();
        }
        if let Some(plan) = start {
            self.begin(ctx, plan);
        }
        if retry {
            // After some of it worked, trying again is for the rest: what is installed already is not
            // ticked again, to be downloaded and installed a second time.
            if let Stage::Working(working) = &self.stage {
                let failed = |product: Product| {
                    working
                        .plan
                        .items
                        .iter()
                        .zip(&working.rows)
                        .any(|(item, row)| item.product == product && matches!(row, Row::Failed(_)))
                };
                self.wanted.desktop = failed(Product::Desktop);
                self.wanted.cli = failed(Product::Cli);
                self.wanted.stats = failed(Product::Stats);
                self.wanted.rust = failed(Product::Rust);
                self.wanted.song_find = failed(Product::SongFind);
                self.wanted.electron = failed(Product::Electron);
                self.wanted.tauri = failed(Product::Tauri);
                self.wanted.gtk = failed(Product::Gtk);
                self.wanted.winui = failed(Product::Winui);
            }
            self.look(ctx);
        }
        if close {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
        // The stars twinkle whatever the stage; thirty frames a second is smooth and costs next to nothing.
        ctx.request_repaint_after(std::time::Duration::from_millis(33));
    }
}

/// The night behind everything: a violet glow at the top, as on the website, stars that twinkle, and --
/// once everything is installed -- notes and confetti drifting down.
fn sky(painter: &egui::Painter, rect: egui::Rect, time: f64, celebrate: bool) {
    let t = time as f32;
    // A radial gradient's poor relation: faint circles stacked, brightest where most overlap.
    let glow = egui::pos2(rect.center().x, rect.top() + 60.0);
    for i in 0..14 {
        painter.circle_filled(glow, 50.0 + i as f32 * 20.0, PRIMARY.gamma_multiply(0.022));
    }
    // The same sky every frame: positions from a fixed seed, only the brightness moves.
    let mut seed = 0x9E37_79B9_u32;
    let mut next = move || {
        seed ^= seed << 13;
        seed ^= seed >> 17;
        seed ^= seed << 5;
        seed as f32 / u32::MAX as f32
    };
    for _ in 0..48 {
        let at = egui::pos2(
            rect.left() + next() * rect.width(),
            rect.top() + next() * rect.height(),
        );
        let (phase, speed, size) = (
            next() * std::f32::consts::TAU,
            0.5 + next() * 1.3,
            0.6 + next() * 1.0,
        );
        let twinkle = 0.3 + 0.7 * (0.5 + 0.5 * (t * speed + phase).sin());
        painter.circle_filled(at, size, TEXT.gamma_multiply(twinkle * 0.5));
    }
    if !celebrate {
        return;
    }
    let colours = [ACCENT, PINK, MINT, GOLD];
    for i in 0..30 {
        let (x, speed, phase) = (next(), 18.0 + next() * 26.0, next() * std::f32::consts::TAU);
        let height = rect.height() + 40.0;
        let y = rect.top() - 20.0 + (next() * height + t * speed) % height;
        let at = egui::pos2(
            rect.left() + x * rect.width() + (t * 0.9 + phase).sin() * 14.0,
            y,
        );
        let colour = colours[i % colours.len()].gamma_multiply(0.75);
        if i % 3 == 0 {
            let note = if i % 2 == 0 { "♪" } else { "♫" };
            painter.text(
                at,
                egui::Align2::CENTER_CENTER,
                note,
                egui::FontId::proportional(15.0),
                colour,
            );
        } else {
            let spin = (t * 2.0 + phase).sin();
            let size = egui::vec2(6.0 * spin.abs().max(0.25), 3.5);
            painter.rect_filled(egui::Rect::from_center_size(at, size), 1.0, colour);
        }
    }
}

/// The mark, floating gently on a glow that breathes, with a few stars going round it.
fn halo(ui: &mut egui::Ui, mark: &egui::TextureHandle, time: f64) {
    let t = time as f32;
    let (rect, _) = ui.allocate_exact_size(egui::vec2(140.0, 112.0), egui::Sense::hover());
    let centre = rect.center() + egui::vec2(0.0, (t * 1.1).sin() * 2.5);
    let breathe = 0.5 + 0.5 * (t * 1.3).sin();
    let painter = ui.painter();
    for i in 0..7 {
        painter.circle_filled(
            centre,
            40.0 + i as f32 * 4.0 + breathe * 5.0,
            PRIMARY.gamma_multiply(0.07),
        );
    }
    for (i, colour) in [ACCENT, PINK, GOLD].into_iter().enumerate() {
        let angle = t * 0.45 + i as f32 * 2.094;
        let at = centre + egui::vec2(angle.cos() * 58.0, angle.sin() * 46.0);
        painter.circle_filled(at, 2.2, colour.gamma_multiply(0.85));
    }
    egui::Image::new(egui::load::SizedTexture::from_handle(mark))
        .corner_radius(16)
        .paint_at(
            ui,
            egui::Rect::from_center_size(centre, egui::vec2(76.0, 76.0)),
        );
}

/// Five bars dancing to music only they can hear: something is happening, and it is happy about it.
fn equalizer(ui: &mut egui::Ui, time: f64) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(44.0, 26.0), egui::Sense::hover());
    for i in 0..5 {
        let t = time as f32 * 3.4 + i as f32 * 1.3;
        let level = 0.2 + 0.8 * (0.5 + 0.5 * ((t).sin() * 0.6 + (t * 1.7).sin() * 0.4));
        let x = rect.left() + 2.0 + i as f32 * 8.5;
        let top = rect.bottom() - rect.height() * level;
        let bar = egui::Rect::from_min_max(egui::pos2(x, top), egui::pos2(x + 5.5, rect.bottom()));
        let colour = if i % 2 == 0 { ACCENT } else { PINK };
        ui.painter().rect_filled(bar, 2.5, colour);
    }
}

/// A rounded card things are grouped on.
fn card() -> egui::Frame {
    egui::Frame::new()
        .fill(PANEL)
        .stroke(egui::Stroke::new(1.0_f32, BORDER))
        .corner_radius(14)
        .inner_margin(14)
}

impl eframe::App for Gui {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.frame(ctx);
    }
}

fn small(text: impl Into<String>) -> egui::RichText {
    egui::RichText::new(text).size(11.0).color(SUBTEXT)
}

fn megabytes(bytes: u64) -> String {
    format!("{:.0} MB", bytes as f64 / 1_048_576.0)
}

fn accent_button(text: &str, size: f32, min: egui::Vec2) -> egui::Button<'static> {
    egui::Button::new(egui::RichText::new(text).size(size).color(ON_ACCENT))
        .fill(ACCENT)
        .corner_radius(12)
        .min_size(min)
}

/// The big friendly line at the top of a screen.
fn headline(ui: &mut egui::Ui, text: &str) {
    ui.label(egui::RichText::new(text).size(21.0).strong().color(TEXT));
}

fn looking(ui: &mut egui::Ui, time: f64) {
    ui.add_space(6.0);
    equalizer(ui, time);
    ui.add_space(12.0);
    headline(ui, "Tuning up…");
    ui.add_space(4.0);
    ui.label(egui::RichText::new("Asking GitHub for the latest release").color(SUBTEXT));
}

/// The choice: which products, on Linux which format, on Windows whether to see the setup's wizard --
/// and the button.
fn ready(
    ui: &mut egui::Ui,
    choosing: &Choosing,
    start: &mut Option<Plan>,
    changed: &mut Option<(usize, Wanted)>,
) {
    let mut wanted = choosing.wanted;
    let mut chosen = choosing.chosen;

    headline(ui, "Hi there! Let's get the music playing.");
    ui.add_space(6.0);
    ui.label(
        egui::RichText::new(format!(
            "Version {}, fresh off the press",
            choosing.found.version()
        ))
        .size(13.0)
        .color(ACCENT),
    );
    ui.add_space(2.0);
    let summary = match &choosing.plan {
        Ok(plan) if plan.megabytes_to_download() < 0.5 => "Downloaded already".to_string(),
        Ok(plan) if plan.items.len() > 1 => format!(
            "{:.0} MB to download, {} at once",
            plan.megabytes_to_download(),
            match plan.items.len() {
                2 => "both",
                3 => "all three",
                4 => "all four",
                5 => "all five",
                6 => "all six",
                7 => "all seven",
                8 => "all eight",
                _ => "all nine",
            }
        ),
        Ok(plan) => format!("{:.0} MB to download", plan.megabytes_to_download()),
        Err(_) if wanted.products().is_none() => "Nothing chosen yet".to_string(),
        Err(_) => {
            let desktop = choosing.desktop_size().filter(|_| wanted.desktop);
            let cli = choosing.cli_size.filter(|_| wanted.cli);
            let stats = choosing.stats_size.filter(|_| wanted.stats);
            let rust = choosing.rust_size.filter(|_| wanted.rust);
            let song_find = choosing.song_find_size.filter(|_| wanted.song_find);
            let shells = [
                choosing.electron_size.filter(|_| wanted.electron),
                choosing.tauri_size.filter(|_| wanted.tauri),
                choosing.gtk_size.filter(|_| wanted.gtk),
                choosing.winui_size.filter(|_| wanted.winui),
            ];
            format!(
                "{} to download",
                megabytes(
                    desktop.unwrap_or(0)
                        + cli.unwrap_or(0)
                        + stats.unwrap_or(0)
                        + rust.unwrap_or(0)
                        + song_find.unwrap_or(0)
                        + shells.iter().flatten().sum::<u64>()
                )
            )
        }
    };
    ui.label(egui::RichText::new(summary).size(13.0).color(SUBTEXT));
    ui.add_space(12.0);

    // A box for each, rather than a list of every combination: they are separate programs, and which of
    // them is wanted is four questions of yes or no. Each says what it is and how big, in the label
    // itself, so a screen reader says it all with the box.
    // What a product this release does not carry says instead of its size, in the label itself rather
    // than only when the pointer is over it: a box that cannot be ticked and does not say why looks
    // broken. Noctorium Stats is the one this is for, against a release from before it.
    let tag = &choosing.found.release.tag;
    let missing = format!("Not in {tag} yet.");
    let or_missing = |what: &str, size: Option<u64>| match size {
        Some(_) => what.to_string(),
        // In place of what it is, which a box that cannot be ticked has less need to say.
        None => format!("not in {tag} yet"),
    };
    card().show(ui, |ui| {
        ui.set_width(360.0);
        ui.with_layout(egui::Layout::top_down(egui::Align::Min), |ui| {
            ui.label(small("What would you like?"));
            ui.add_space(6.0);
            let desktop = product_label(
                ui,
                "Noctorium",
                "the music player, in a window",
                choosing.desktop_size(),
            );
            ui.checkbox(&mut wanted.desktop, desktop);
            ui.add_space(4.0);
            let cli = product_label(
                ui,
                "Noctorium CLI",
                &or_missing("the same player, in a terminal", choosing.cli_size),
                choosing.cli_size,
            );
            ui.add_enabled(
                choosing.cli_size.is_some(),
                egui::Checkbox::new(&mut wanted.cli, cli),
            )
            .on_disabled_hover_text(missing.as_str());
            ui.add_space(4.0);
            let stats = product_label(
                ui,
                "Noctorium Stats",
                &or_missing("your listening, in figures", choosing.stats_size),
                choosing.stats_size,
            );
            ui.add_enabled(
                choosing.stats_size.is_some(),
                egui::Checkbox::new(&mut wanted.stats, stats),
            )
            .on_disabled_hover_text(missing.as_str());
            ui.add_space(4.0);
            let song_find = product_label(
                ui,
                "Noctorium Song Find",
                &or_missing("which song is playing", choosing.song_find_size),
                choosing.song_find_size,
            );
            ui.add_enabled(
                choosing.song_find_size.is_some(),
                egui::Checkbox::new(&mut wanted.song_find, song_find),
            )
            .on_disabled_hover_text(missing.as_str());
        });
    });

    // Only where there is a choice to make, which is Linux, and only for Noctorium itself. The ones this
    // release does not carry, or this machine cannot use, are listed but cannot be picked, so nobody is
    // left wondering where the Flatpak went.
    if wanted.desktop && choosing.offers.len() > 1 {
        ui.add_space(10.0);
        let current = choosing
            .offers
            .get(choosing.chosen)
            .map(|o| o.method.describe())
            .unwrap_or("");
        // In a box of its own width, so that it sits in the middle like everything else rather than
        // at the left of the whole column.
        ui.allocate_ui_with_layout(
            egui::vec2(260.0, 0.0),
            egui::Layout::top_down(egui::Align::Min),
            |ui| {
                egui::ComboBox::from_id_salt("format")
                    .width(260.0)
                    .selected_text(current)
                    .show_ui(ui, |ui| {
                        for (index, offer) in choosing.offers.iter().enumerate() {
                            let label = match &offer.unavailable {
                                None if offer.recommended => {
                                    format!("{}  (recommended)", offer.method.describe())
                                }
                                None => offer.method.describe().to_string(),
                                Some(_) => {
                                    format!("{}  (not available)", offer.method.describe())
                                }
                            };
                            let entry = egui::Button::selectable(index == choosing.chosen, label);
                            let entry = ui
                                .add_enabled(offer.unavailable.is_none(), entry)
                                .on_disabled_hover_text(
                                    offer.unavailable.clone().unwrap_or_default(),
                                );
                            if entry.clicked() {
                                chosen = index;
                            }
                        }
                    });
            },
        );
        if let Some(offer) = choosing.offers.get(choosing.chosen) {
            ui.add_space(2.0);
            ui.label(small(offer.method.explain()));
        }
    }

    ui.add_space(16.0);
    let ready = choosing.plan.as_ref().ok();
    let label = match wanted.products() {
        Some(products) if products.count() == 3 => "Install all three",
        Some(products) if products.count() == 2 => "Install both",
        Some(Products::CLI) => "Install Noctorium CLI",
        Some(Products::STATS) => "Install Noctorium Stats",
        Some(_) => "Install Noctorium",
        None => "Install",
    };
    let button = accent_button(label, 16.0, egui::vec2(230.0, 40.0));
    if ui.add_enabled(ready.is_some(), button).clicked() {
        *start = ready.cloned();
    }

    // Out of the way, for the few who want it: the same install, with the setup's own pages, where the
    // folder can be chosen. Everybody else gets the folder Noctorium is already in, or Program Files.
    if choosing.wizard_possible() {
        ui.add_space(8.0);
        ui.checkbox(
            &mut wanted.wizard,
            small("Choose the folder myself, in the Noctorium setup"),
        )
        .on_hover_text(
            "Opens the setup's own pages, as the setup .exe does, instead of installing with a \
             progress bar and nothing to click.",
        );
    }

    ui.add_space(10.0);
    let Some(plan) = ready else {
        if let Err(why) = &choosing.plan {
            ui.label(small(why.as_str()));
        }
        if (wanted, chosen) != (choosing.wanted, choosing.chosen) {
            *changed = Some((chosen, wanted));
        }
        return;
    };
    for note in &plan.notes {
        ui.label(small(note.as_str()));
        ui.add_space(2.0);
    }
    ui.label(small(
        "Everything is checked against the checksum published with the release before anything \
         is run. No surprises.",
    ));
    if plan.needs_password() {
        ui.add_space(4.0);
        ui.label(small("Your password will be asked for at the end."));
    }
    if (wanted, chosen) != (choosing.wanted, choosing.chosen) {
        *changed = Some((chosen, wanted));
    }
}

/// "Noctorium  the music player, in a window, 327 MB", in two sizes.
fn product_label(
    ui: &egui::Ui,
    name: &str,
    what: &str,
    size: Option<u64>,
) -> egui::text::LayoutJob {
    let mut job = egui::text::LayoutJob::default();
    let style = ui.style();
    egui::RichText::new(name).size(15.0).color(TEXT).append_to(
        &mut job,
        style,
        egui::FontSelection::Default,
        egui::Align::Center,
    );
    let detail = match size {
        Some(size) => format!("   {what}, {}", megabytes(size)),
        None => format!("   {what}"),
    };
    egui::RichText::new(detail)
        .size(12.0)
        .color(SUBTEXT)
        .append_to(
            &mut job,
            style,
            egui::FontSelection::Default,
            egui::Align::Center,
        );
    job
}

/// A row for each product while the work goes on: its bar, and what it is doing.
fn progress(ui: &mut egui::Ui, working: &Working, time: f64) {
    let heading = match working.installing() {
        Some(item) => format!("Installing {}", working.plan.items[item].product.name()),
        None => "Downloading".to_string(),
    };
    equalizer(ui, time);
    ui.add_space(10.0);
    headline(ui, &heading);
    ui.add_space(4.0);
    let quip = QUIPS[(time / 3.5) as usize % QUIPS.len()];
    ui.label(egui::RichText::new(quip).size(13.0).italics().color(ACCENT));
    ui.add_space(14.0);
    card().show(ui, |ui| {
        ui.set_width(340.0);
        rows(ui, working, time);
    });

    if let Some(item) = working.installing() {
        ui.add_space(12.0);
        ui.label(small(
            "The download matched the checksum published with it.",
        ));
        let item = &working.plan.items[item];
        let what = if item.escalation.is_some() {
            "Your desktop will ask for your password."
        } else {
            match item.actions.first() {
                Some(Action::InstallMsi { wizard: false, .. }) => {
                    "Windows asks for permission, and then shows its own progress bar."
                }
                Some(Action::InstallMsi { wizard: true, .. }) => {
                    "The Noctorium setup takes over from here."
                }
                Some(Action::Run { .. }) if item.method == Method::WindowsSetup => {
                    "The Noctorium setup takes over from here."
                }
                Some(Action::UnpackCli { .. } | Action::UnpackStats { .. }) => {
                    "Unpacking it into a folder of its own."
                }
                _ => "",
            }
        };
        if !what.is_empty() {
            ui.add_space(4.0);
            ui.label(small(what));
        }
    }
}

fn rows(ui: &mut egui::Ui, working: &Working, time: f64) {
    let count = working.rows.len();
    for (index, (item, row)) in working.plan.items.iter().zip(&working.rows).enumerate() {
        let (fraction, said) = match row {
            Row::Downloading { done, total } => (
                if *total > 0 {
                    (*done as f32 / *total as f32).min(1.0)
                } else {
                    0.0
                },
                format!("{} of {}", megabytes(*done), megabytes(*total)),
            ),
            Row::Checked(Fetched::AlreadyHere) => {
                (1.0, "Downloaded already, and checked".to_string())
            }
            Row::Checked(_) => (1.0, "Downloaded and checked".to_string()),
            Row::Installing => (1.0, "Installing".to_string()),
            Row::Installed(_) => (1.0, "Installed ✔".to_string()),
            Row::Failed(_) => (0.0, "Not installed".to_string()),
        };
        let colour = match row {
            Row::Installed(_) => MINT,
            _ => SUBTEXT,
        };
        let moving = matches!(row, Row::Downloading { .. } | Row::Installing);
        ui.allocate_ui_with_layout(
            egui::vec2(340.0, 0.0),
            egui::Layout::top_down(egui::Align::Min),
            |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        egui::RichText::new(item.product.name())
                            .size(13.0)
                            .color(TEXT),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(egui::RichText::new(said).size(12.0).color(colour));
                    });
                });
                // Under the bar rather than inside it, the words: a progress bar draws its text from its
                // left edge across the whole width, not within the part that is filled, so text chosen
                // to read against the accent turns invisible the moment it runs off the end of it.
                let bar = ui.add(
                    egui::ProgressBar::new(fraction)
                        .desired_width(340.0)
                        .desired_height(10.0)
                        .corner_radius(5)
                        .fill(if matches!(row, Row::Installed(_)) {
                            MINT
                        } else {
                            ACCENT
                        }),
                );
                // A glint running along the filled part, so a bar that is waiting on the network still
                // looks alive.
                if moving && fraction > 0.0 {
                    let filled = egui::Rect::from_min_size(
                        bar.rect.min,
                        egui::vec2(bar.rect.width() * fraction, bar.rect.height()),
                    );
                    let x = filled.left() - 30.0
                        + (time as f32 * 0.7).fract() * (filled.width() + 60.0);
                    let painter = ui.painter().with_clip_rect(filled);
                    for (width, alpha) in [(36.0, 0.10), (20.0, 0.14), (8.0, 0.2)] {
                        painter.rect_filled(
                            egui::Rect::from_center_size(
                                egui::pos2(x, filled.center().y),
                                egui::vec2(width, filled.height()),
                            ),
                            0.0,
                            egui::Color32::WHITE.gamma_multiply(alpha),
                        );
                    }
                }
            },
        );
        if index + 1 < count {
            ui.add_space(12.0);
        }
    }
}

/// How it went, product by product, once nothing more is happening.
fn ended(ui: &mut egui::Ui, working: &Working, retry: &mut bool, close: &mut bool) {
    let installed: Vec<usize> = (0..working.rows.len())
        .filter(|i| matches!(working.rows[*i], Row::Installed(_)))
        .collect();
    let title = match (installed.len(), working.rows.len()) {
        (1, 1) => format!("{} is installed.", working.plan.items[0].product.name()),
        (2, 2) => "Both are installed.".to_string(),
        (all, count) if all == count => "All three are installed.".to_string(),
        (0, _) => "That did not work.".to_string(),
        _ => "That did not all work.".to_string(),
    };
    headline(
        ui,
        match installed.len() {
            n if n == working.rows.len() => "All set! Time to press play.",
            0 => "Hmm, that didn't go to plan.",
            _ => "Nearly there.",
        },
    );
    ui.add_space(4.0);
    ui.label(egui::RichText::new(title).size(15.0).color(SUBTEXT));
    ui.add_space(12.0);

    egui::ScrollArea::vertical()
        .id_salt("outcome")
        .max_height(170.0)
        .show(ui, |ui| {
            for (item, row) in working.plan.items.iter().zip(&working.rows) {
                let name = item.product.name();
                match row {
                    Row::Installed(note) => {
                        if working.rows.len() > 1 {
                            ui.label(
                                egui::RichText::new(format!("{name} is installed."))
                                    .size(13.0)
                                    .color(TEXT),
                            );
                        }
                        ui.label(
                            egui::RichText::new(item.start.as_str())
                                .size(12.0)
                                .color(SUBTEXT),
                        );
                        if let Some(note) = note {
                            ui.label(small(note.as_str()));
                        }
                    }
                    Row::Failed(why) => {
                        ui.label(
                            egui::RichText::new(format!("{name} was not installed."))
                                .size(13.0)
                                .color(TEXT),
                        );
                        ui.label(egui::RichText::new(why.as_str()).size(12.0).color(SUBTEXT));
                    }
                    _ => {}
                }
                ui.add_space(8.0);
            }
        });
    ui.add_space(10.0);

    if working.all_installed() {
        if ui
            .add(accent_button("Close", 15.0, egui::vec2(150.0, 36.0)))
            .clicked()
        {
            *close = true;
        }
        return;
    }
    // What was installed stays installed, and what was downloaded stays downloaded: trying again does
    // the rest without fetching it twice.
    if ui
        .add(accent_button("Try again", 15.0, egui::vec2(150.0, 36.0)))
        .clicked()
    {
        *retry = true;
    }
    ui.add_space(8.0);
    let button = egui::Button::new(egui::RichText::new("Close").size(13.0).color(SUBTEXT))
        .min_size(egui::vec2(150.0, 30.0));
    if ui.add(button).clicked() {
        *close = true;
    }
}

fn failed(ui: &mut egui::Ui, why: &str, retry: &mut bool, close: &mut bool) {
    headline(ui, "Hmm, that didn't go to plan.");
    ui.add_space(10.0);
    egui::ScrollArea::vertical()
        .id_salt("failure")
        .max_height(110.0)
        .show(ui, |ui| {
            ui.label(egui::RichText::new(why).size(12.0).color(SUBTEXT));
        });
    ui.add_space(14.0);
    // Most of what goes wrong here is a network that was briefly not there, so the obvious answer is to
    // ask again rather than to start the program again.
    if ui
        .add(accent_button("Try again", 15.0, egui::vec2(150.0, 36.0)))
        .clicked()
    {
        *retry = true;
    }
    ui.add_space(8.0);
    let button = egui::Button::new(egui::RichText::new("Close").size(13.0).color(SUBTEXT))
        .min_size(egui::vec2(150.0, 30.0));
    if ui.add(button).clicked() {
        *close = true;
    }
}
