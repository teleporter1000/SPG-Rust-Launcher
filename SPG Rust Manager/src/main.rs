#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
pub const MODPACK_VERSION: &str = "Modpack 0.2.3";
pub const SPG_VERSION: &str = "5.2";
pub const APP_VERSION: &str = "2.4";

mod logic;

use std::sync::mpsc::{self, Receiver};
use std::sync::Arc;
use std::time::Duration;

use eframe::egui::{
    self, pos2, vec2, Align2, Color32, FontFamily, FontId, Rect, Rounding, Sense, Stroke,
    TextureHandle, TextureOptions,
};
use logic::Modo;

const APP_ICON: &[u8] = include_bytes!("../app_icon.ico");

// ---------------------------------------------------------------------------
// Diseño (réplica de la versión Tkinter 2.4: ventana 410x300)
// ---------------------------------------------------------------------------
const ANCHO: f32 = 410.0;
const ALTO: f32 = 300.0;

/// Tk mide las fuentes en puntos; a 96 ppp, 1 pt = 4/3 px.
const PT: f32 = 4.0 / 3.0;

const C_FONDO: Color32 = Color32::from_rgb(0xF0, 0xF0, 0xF0);
const C_TEXTO: Color32 = Color32::BLACK;
const C_AZUL: Color32 = Color32::from_rgb(0x00, 0x00, 0xFF);
const C_BOTON: Color32 = Color32::from_rgb(0xE1, 0xE1, 0xE1);
const C_BOTON_BORDE: Color32 = Color32::from_rgb(0xAD, 0xAD, 0xAD);
const C_BOTON_HOVER: Color32 = Color32::from_rgb(0xE5, 0xF1, 0xFB);
const C_BOTON_PULSADO: Color32 = Color32::from_rgb(0xCC, 0xE4, 0xF7);
const C_BOTON_BORDE_HOVER: Color32 = Color32::from_rgb(0x00, 0x78, 0xD7);
const C_DESHABILITADO: Color32 = Color32::from_rgb(0x83, 0x83, 0x83);

/// Logo: icon.png (2048x482) reducido 8 veces, como `subsample(8, 8)` en Tk.
const LOGO_TAM: egui::Vec2 = egui::Vec2::new(256.0, 61.0);

const F_HELVETICA: &str = "spg_arial";
const F_HELVETICA_NEGRITA: &str = "spg_arial_negrita";
const F_BOTON: &str = "spg_segoe";

fn fuente(familia: &str, puntos: f32) -> FontId {
    FontId::new(puntos * PT, FontFamily::Name(familia.into()))
}

// ---------------------------------------------------------------------------
// Carga de recursos
// ---------------------------------------------------------------------------
fn cargar_icono() -> Option<egui::IconData> {
    let img = image::load_from_memory_with_format(APP_ICON, image::ImageFormat::Ico)
        .or_else(|_| image::load_from_memory(APP_ICON))
        .ok()?
        .into_rgba8();
    let (width, height) = img.dimensions();
    Some(egui::IconData {
        rgba: img.into_raw(),
        width,
        height,
    })
}

fn cargar_logo(ctx: &egui::Context) -> Option<TextureHandle> {
    let img = image::load_from_memory(logic::embebido::LOGO_PNG)
        .ok()?
        .resize_exact(
            LOGO_TAM.x as u32,
            LOGO_TAM.y as u32,
            image::imageops::FilterType::Triangle,
        )
        .into_rgba8();
    let size = [img.width() as usize, img.height() as usize];
    let color = egui::ColorImage::from_rgba_unmultiplied(size, img.as_raw());
    Some(ctx.load_texture("logo", color, TextureOptions::LINEAR))
}

/// Tk traduce "Helvetica" a Arial en Windows y usa Segoe UI 9 en los botones.
fn configurar_fuentes(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    let dir = std::env::var_os("WINDIR")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| "C:\\Windows".into())
        .join("Fonts");
    let base = fonts
        .families
        .get(&FontFamily::Proportional)
        .cloned()
        .unwrap_or_default();

    for (nombre, archivo) in [
        (F_HELVETICA, "arial.ttf"),
        (F_HELVETICA_NEGRITA, "arialbd.ttf"),
        (F_BOTON, "segoeui.ttf"),
    ] {
        let mut familia = base.clone();
        if let Ok(bytes) = std::fs::read(dir.join(archivo)) {
            fonts
                .font_data
                .insert(nombre.into(), egui::FontData::from_owned(bytes));
            familia.insert(0, nombre.into());
        }
        fonts
            .families
            .insert(FontFamily::Name(nombre.into()), familia);
    }
    ctx.set_fonts(fonts);
}

// ---------------------------------------------------------------------------
// Aplicación
// ---------------------------------------------------------------------------
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Pantalla {
    /// "Seleccione su Launcher"
    Launcher,
    /// "Seleccione la acción"
    Accion,
}

struct SpgApp {
    logo: Option<TextureHandle>,
    pantalla: Pantalla,
    modo: Modo,
    /// Operación en curso: modo ejecutado + canal por el que llega el resultado.
    tarea: Option<(Modo, Receiver<Result<(), String>>)>,
}

impl SpgApp {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        configurar_fuentes(&cc.egui_ctx);
        Self {
            logo: cargar_logo(&cc.egui_ctx),
            pantalla: Pantalla::Launcher,
            modo: logic::detectar_estado_inicial(),
            tarea: None,
        }
    }

    fn iniciar_operacion(&mut self) {
        let modo = self.modo;
        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || {
            let resultado = match modo {
                Modo::Instalar => logic::instalar_modpack(),
                Modo::Desinstalar => logic::desinstalar_modpack(),
            };
            let _ = tx.send(resultado);
        });
        self.tarea = Some((modo, rx));
    }

    fn revisar_operacion(&mut self, ctx: &egui::Context) {
        let Some((modo, rx)) = &self.tarea else { return };
        let modo = *modo;
        let resultado = match rx.try_recv() {
            Ok(r) => r,
            Err(mpsc::TryRecvError::Empty) => return,
            Err(mpsc::TryRecvError::Disconnected) => {
                Err("La operación terminó inesperadamente.".to_string())
            }
        };
        self.tarea = None;

        match resultado {
            Ok(()) => {
                let texto = match modo {
                    Modo::Instalar => "Instalación completada.",
                    Modo::Desinstalar => "Desinstalación completada.",
                };
                mostrar_dialogo("Completado", texto, rfd::MessageLevel::Info);
                // Como en la 2.4, la aplicación se cierra al terminar.
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
            Err(e) => mostrar_dialogo("Error", &e, rfd::MessageLevel::Error),
        }
    }
}

fn mostrar_dialogo(titulo: &str, texto: &str, nivel: rfd::MessageLevel) {
    rfd::MessageDialog::new()
        .set_title(titulo)
        .set_description(texto)
        .set_level(nivel)
        .set_buttons(rfd::MessageButtons::Ok)
        .show();
}

/// Botón con el aspecto clásico de Windows que usa Tk.
fn boton(ui: &mut egui::Ui, rect: Rect, texto: &str, habilitado: bool) -> egui::Response {
    let sense = if habilitado { Sense::click() } else { Sense::hover() };
    let resp = ui.allocate_rect(rect, sense);
    let (fill, borde) = if !habilitado {
        (C_BOTON, Color32::from_rgb(0xBF, 0xBF, 0xBF))
    } else if resp.is_pointer_button_down_on() {
        (C_BOTON_PULSADO, Color32::from_rgb(0x00, 0x54, 0x99))
    } else if resp.hovered() {
        (C_BOTON_HOVER, C_BOTON_BORDE_HOVER)
    } else {
        (C_BOTON, C_BOTON_BORDE)
    };
    let painter = ui.painter();
    painter.rect(rect, Rounding::ZERO, fill, Stroke::new(1.0_f32, borde));
    painter.text(
        rect.center(),
        Align2::CENTER_CENTER,
        texto,
        fuente(F_BOTON, 9.0),
        if habilitado { C_TEXTO } else { C_DESHABILITADO },
    );
    resp
}

/// Radiobutton de Tk: círculo blanco con punto negro y texto Helvetica 10 a la derecha.
fn radio(ui: &mut egui::Ui, x: f32, y: f32, texto: &str, marcado: bool, habilitado: bool) -> bool {
    let galeria = ui.painter().layout_no_wrap(
        texto.to_owned(),
        fuente(F_HELVETICA, 10.0),
        if habilitado { C_TEXTO } else { C_DESHABILITADO },
    );
    let alto = 26.0;
    let rect = Rect::from_min_size(pos2(x, y), vec2(26.0 + galeria.size().x + 4.0, alto));
    let sense = if habilitado { Sense::click() } else { Sense::hover() };
    let resp = ui.allocate_rect(rect, sense);
    let painter = ui.painter();

    let centro = pos2(x + 10.0, y + alto / 2.0);
    painter.circle(
        centro,
        6.5,
        Color32::WHITE,
        Stroke::new(1.0_f32, Color32::from_rgb(0x33, 0x33, 0x33)),
    );
    if marcado {
        painter.circle_filled(centro, 3.0, if habilitado { C_TEXTO } else { C_DESHABILITADO });
    }
    painter.galley(
        pos2(x + 25.0, y + (alto - galeria.size().y) / 2.0),
        galeria,
        C_TEXTO,
    );
    resp.clicked()
}

impl eframe::App for SpgApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.revisar_operacion(ctx);
        let ocupado = self.tarea.is_some();
        if ocupado {
            ctx.request_repaint_after(Duration::from_millis(100));
        }

        egui::CentralPanel::default()
            .frame(egui::Frame::none().fill(C_FONDO))
            .show(ctx, |ui| {
                let painter = ui.painter().clone();
                let centro_x = ANCHO / 2.0;

                // Logo (o texto rojo si no se pudo cargar, como en la 2.4).
                let logo_rect = Rect::from_min_size(pos2((ANCHO - LOGO_TAM.x) / 2.0, 5.0), LOGO_TAM);
                match &self.logo {
                    Some(t) => {
                        let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
                        painter.image(t.id(), logo_rect, uv, Color32::WHITE);
                    }
                    None => {
                        painter.text(
                            logo_rect.center(),
                            Align2::CENTER_CENTER,
                            format!("SPG {SPG_VERSION}"),
                            fuente(F_HELVETICA_NEGRITA, 24.0),
                            Color32::RED,
                        );
                    }
                }

                painter.text(
                    pos2(centro_x, 90.0),
                    Align2::CENTER_CENTER,
                    format!("Bienvenido al instalador simple de SPG {SPG_VERSION} {MODPACK_VERSION}"),
                    // Ajustado a ojo: el texto hinteado por GDI en Tk sale más estrecho.
                    fuente(F_HELVETICA, 8.6),
                    C_TEXTO,
                );

                let subtitulo = match (self.pantalla, &self.tarea) {
                    (_, Some((Modo::Instalar, _))) => "Instalando, por favor espera...",
                    (_, Some((Modo::Desinstalar, _))) => "Desinstalando, por favor espera...",
                    (Pantalla::Launcher, None) => "Seleccione su Launcher",
                    (Pantalla::Accion, None) => "Seleccione la acción",
                };
                painter.text(
                    pos2(centro_x, 121.0),
                    Align2::CENTER_CENTER,
                    subtitulo,
                    fuente(F_HELVETICA, 9.6),
                    C_AZUL,
                );

                match self.pantalla {
                    Pantalla::Launcher => {
                        radio(ui, 90.0, 146.0, "Minecraft Launcher", true, true);
                    }
                    Pantalla::Accion => {
                        if radio(ui, 90.0, 146.0, "Instalar", self.modo == Modo::Instalar, !ocupado) {
                            self.modo = Modo::Instalar;
                        }
                        if radio(
                            ui,
                            90.0,
                            172.0,
                            "Desinstalar",
                            self.modo == Modo::Desinstalar,
                            !ocupado,
                        ) {
                            self.modo = Modo::Desinstalar;
                        }
                    }
                }

                let aceptar = Rect::from_min_size(pos2(122.0, 259.0), vec2(80.0, 26.0));
                let cancelar = Rect::from_min_size(pos2(208.0, 259.0), vec2(80.0, 26.0));
                if boton(ui, aceptar, "Aceptar", !ocupado).clicked() {
                    match self.pantalla {
                        Pantalla::Launcher => {
                            self.modo = logic::detectar_estado_inicial();
                            self.pantalla = Pantalla::Accion;
                        }
                        Pantalla::Accion => self.iniciar_operacion(),
                    }
                }
                if boton(ui, cancelar, "Cancelar", !ocupado).clicked() {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
            });
    }
}

fn main() -> eframe::Result<()> {
    let mut viewport = egui::ViewportBuilder::default()
        .with_title(format!("SPG Modpack Manager {APP_VERSION}"))
        .with_inner_size([ANCHO, ALTO])
        .with_min_inner_size([ANCHO, ALTO])
        .with_max_inner_size([ANCHO, ALTO])
        .with_resizable(false)
        .with_maximize_button(false);
    if let Some(icono) = cargar_icono() {
        viewport = viewport.with_icon(Arc::new(icono));
    }

    let options = eframe::NativeOptions {
        viewport,
        centered: true,
        ..Default::default()
    };

    eframe::run_native(
        "SPG Modpack Manager",
        options,
        Box::new(|cc| Ok(Box::new(SpgApp::new(cc)))),
    )
}
