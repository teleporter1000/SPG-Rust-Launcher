#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
pub const SPG_VERSION: &str = "5.2";
pub const APP_VERSION: &str = "2.5.1r";

mod logic;

use std::sync::mpsc::{self, Receiver};
use std::sync::Arc;
use std::time::Duration;

use eframe::egui::{
    self, pos2, text::LayoutJob, vec2, Align2, Color32, CursorIcon, FontFamily, FontId, Painter,
    Pos2, Rect, Rounding, Sense, Shape, Stroke, TextFormat, TextureHandle, TextureOptions,
};
use logic::Modo;

// ---------------------------------------------------------------------------
// Recursos
// ---------------------------------------------------------------------------
/// Icono de la aplicación (ventana y barra de tareas): el mismo que el del .exe.
const APP_ICON: &[u8] = include_bytes!("../app_icon.ico");
/// Logo de Rust (rust.svg convertido a PNG por build.rs) para la barra de título.
const ICONO_RUST_PNG: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/icono_ventana.png"));
const TITULO: &str = "SPG Modpack-SYNC v0.9 Installer (for SPG 5.2)";

/// Fondo del panel izquierdo: `data/assets/banner.png`, incrustado por build.rs si existe.
mod banner {
    include!(concat!(env!("OUT_DIR"), "/banner.rs"));
}const WEB: &str = "https://spanishprogamers.es/";

// ---------------------------------------------------------------------------
// Diseño estilo Apple (modo oscuro): fondo único, banner a la izquierda y
// opciones a la derecha. Sin degradados.
// ---------------------------------------------------------------------------
const ANCHO: f32 = 760.0;
/// Barra de título propia (sustituye a la de Windows).
const BARRA_ALTO: f32 = 36.0;
/// Alto de la zona de contenido (paneles + pie), bajo la barra de título.
const CONTENIDO_ALTO: f32 = 448.0;
/// Alto total de la ventana.
const ALTO: f32 = BARRA_ALTO + CONTENIDO_ALTO;
/// Ancho del panel izquierdo (banner).
const PANEL_IZQ: f32 = 340.0;
const PADDING: f32 = 32.0;
const PIE_ALTO: f32 = 36.0;
/// Radio de los grupos (listas agrupadas de iOS / macOS).
const RADIO_GRUPO: f32 = 12.0;
/// Sangría de las cabeceras y la línea de estado: alineadas con la curva de las opciones.
const SANGRIA: f32 = 6.0;

// Colores. Todos los rojos de la interfaz usan #AD1519.
const C_ROJO: Color32 = Color32::from_rgb(0xAD, 0x15, 0x19);
const C_ROJO_HOVER: Color32 = Color32::from_rgb(0xC4, 0x1E, 0x23);
const C_ROJO_PULSADO: Color32 = Color32::from_rgb(0x94, 0x11, 0x15);
const C_FONDO: Color32 = Color32::from_rgb(0x1C, 0x1C, 0x1E); // systemBackground (elevado)
const C_CELDA: Color32 = Color32::from_rgb(0x2C, 0x2C, 0x2E); // secondarySystemGroupedBackground
const C_CELDA_HOVER: Color32 = Color32::from_rgb(0x3A, 0x3A, 0x3C); // tertiary
const C_SEPARADOR: Color32 = Color32::from_rgb(0x38, 0x38, 0x3A); // separator
const C_SEGMENTO_ACTIVO: Color32 = Color32::from_rgb(0x63, 0x63, 0x66); // systemGray
const C_ETIQUETA: Color32 = Color32::WHITE; // label
const C_ETIQUETA_2: Color32 = Color32::from_rgb(0x98, 0x98, 0x9F); // secondaryLabel
const C_ETIQUETA_3: Color32 = Color32::from_rgb(0x63, 0x63, 0x66); // tertiaryLabel
const C_VERDE: Color32 = Color32::from_rgb(0x30, 0xD1, 0x58); // systemGreen
/// Azul del sistema (systemBlue, modo oscuro) al pasar por el enlace.
const C_ENLACE_HOVER: Color32 = Color32::from_rgb(0x0A, 0x84, 0xFF);

// Fuentes: Segoe UI de Windows, en los pesos que usaría SF Pro.
const F_REGULAR: &str = "segoe_regular";
const F_SEMI: &str = "segoe_semibold";
const F_NEGRITA: &str = "segoe_bold";

fn fuente(familia: &str, px: f32) -> FontId {
    FontId::new(px, FontFamily::Name(familia.into()))
}

// ---------------------------------------------------------------------------
// Carga de recursos
// ---------------------------------------------------------------------------
fn cargar_icono_ventana() -> Option<egui::IconData> {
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

/// Logo de Rust para la barra de título, pintado del gris secundario (el del texto del pie),
/// conservando su transparencia.
fn cargar_icono_rust(ctx: &egui::Context) -> Option<TextureHandle> {
    let mut img = image::load_from_memory(ICONO_RUST_PNG)
        .ok()?
        .resize_exact(36, 36, image::imageops::FilterType::Lanczos3)
        .into_rgba8();
    let [r, g, b, _] = C_ETIQUETA_2.to_array();
    for p in img.pixels_mut() {
        p.0[0] = r;
        p.0[1] = g;
        p.0[2] = b;
    }
    let size = [img.width() as usize, img.height() as usize];
    let color = egui::ColorImage::from_rgba_unmultiplied(size, img.as_raw());
    Some(ctx.load_texture("icono_rust", color, TextureOptions::LINEAR))
}

/// Carga banner.png recortado para cubrir el panel izquierdo (como `background-size: cover`),
/// al doble de resolución para que se vea nítido con escalado de pantalla.
fn cargar_banner(ctx: &egui::Context, tam: egui::Vec2) -> Option<TextureHandle> {
    let bytes = banner::BANNER?;
    let img = image::load_from_memory(bytes)
        .ok()?
        .resize_to_fill(
            (tam.x * 2.0) as u32,
            (tam.y * 2.0) as u32,
            image::imageops::FilterType::Lanczos3,
        )
        .into_rgba8();
    let size = [img.width() as usize, img.height() as usize];
    let color = egui::ColorImage::from_rgba_unmultiplied(size, img.as_raw());
    Some(ctx.load_texture("banner", color, TextureOptions::LINEAR))
}
/// Pide a Windows 11 (DWM) esquinas redondeadas y un borde fino gris para la ventana,
/// ya que al quitar la barra de Windows la ventana quedaría con esquinas rectas.
/// En Windows 10 estas opciones no existen y simplemente se ignoran.
#[cfg(windows)]
fn redondear_ventana(cc: &eframe::CreationContext<'_>) {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use windows_sys::Win32::Graphics::Dwm::{
        DwmSetWindowAttribute, DWMWA_BORDER_COLOR, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND,
    };

    let Ok(handle) = cc.window_handle() else { return };
    let RawWindowHandle::Win32(win32) = handle.as_raw() else { return };
    let hwnd = win32.hwnd.get() as windows_sys::Win32::Foundation::HWND;

    let esquinas = DWMWCP_ROUND;
    // COLORREF es 0x00BBGGRR: #38383A (separador).
    let borde: u32 = 0x003A_3838;
    // SAFETY: hwnd es la ventana viva de esta aplicación y los punteros apuntan a
    // valores locales del tamaño indicado.
    unsafe {
        DwmSetWindowAttribute(
            hwnd,
            DWMWA_WINDOW_CORNER_PREFERENCE as u32,
            &esquinas as *const _ as *const core::ffi::c_void,
            std::mem::size_of_val(&esquinas) as u32,
        );
        DwmSetWindowAttribute(
            hwnd,
            DWMWA_BORDER_COLOR as u32,
            &borde as *const _ as *const core::ffi::c_void,
            std::mem::size_of_val(&borde) as u32,
        );
    }
}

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
        (F_REGULAR, "segoeui.ttf"),
        (F_SEMI, "seguisb.ttf"),
        (F_NEGRITA, "segoeuib.ttf"),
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

/// Abre la web en el navegador predeterminado de Windows.
fn abrir_web() {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let _ = std::process::Command::new("rundll32")
            .args(["url.dll,FileProtocolHandler", WEB])
            .creation_flags(CREATE_NO_WINDOW)
            .spawn();
    }
}

// ---------------------------------------------------------------------------
// Utilidades de dibujo
// ---------------------------------------------------------------------------

/// Texto con espaciado entre letras opcional.
fn texto(
    painter: &Painter,
    pos: Pos2,
    align: Align2,
    texto: &str,
    font_id: FontId,
    color: Color32,
    espaciado: f32,
) -> Rect {
    let mut job = LayoutJob::default();
    job.append(
        texto,
        0.0,
        TextFormat {
            font_id,
            color,
            extra_letter_spacing: espaciado,
            ..Default::default()
        },
    );
    let galley = painter.ctx().fonts(|f| f.layout_job(job));
    let rect = align.anchor_size(pos, galley.size());
    painter.galley(rect.min, galley, color);
    rect
}

/// Cabecera de sección de una lista agrupada (mayúsculas, gris secundario).
fn cabecera(painter: &Painter, pos: Pos2, t: &str) {
    texto(painter, pos, Align2::LEFT_TOP, t, fuente(F_REGULAR, 12.0), C_ETIQUETA_2, 0.4);
}

/// Marca de verificación al estilo SF Symbols ("checkmark").
fn checkmark(painter: &Painter, c: Pos2, color: Color32) {
    painter.add(Shape::line(
        vec![c + vec2(-5.5, 0.5), c + vec2(-1.8, 4.2), c + vec2(5.5, -4.5)],
        Stroke::new(2.2_f32, color),
    ));
}

fn mano_si(ui: &egui::Ui, hover: bool) {
    if hover {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
}

// ---------------------------------------------------------------------------
// Componentes
// ---------------------------------------------------------------------------
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Launcher {
    Minecraft,
    PolyMc,
    Prism,
}

/// Orden en que aparecen en el selector.
const LAUNCHERS: [Launcher; 3] = [Launcher::Minecraft, Launcher::PolyMc, Launcher::Prism];
const FILA_ALTO: f32 = 44.0;

impl Launcher {
    fn nombre(self) -> &'static str {
        match self {
            Launcher::Minecraft => "Minecraft Launcher",
            Launcher::PolyMc => "PolyMC",
            Launcher::Prism => "Prism Launcher",
        }
    }

    /// Launchers con instalación disponible.
    fn soportado(self) -> bool {
        matches!(self, Launcher::Minecraft | Launcher::PolyMc | Launcher::Prism)
    }

    /// Si el modpack ya está instalado para este launcher.
    fn instalado(self) -> bool {
        match self {
            Launcher::Minecraft => logic::detectar_estado_inicial() == Modo::Desinstalar,
            Launcher::PolyMc => logic::polymc_instalado(),
            Launcher::Prism => logic::prism_instalado(),
        }
    }
}

/// Lista agrupada (como en Ajustes de iOS): filas con separador y ✓ en la seleccionada.
/// Devuelve el launcher pulsado, si lo hay.
fn lista_launchers(
    ui: &mut egui::Ui,
    rect: Rect,
    actual: Launcher,
    habilitado: bool,
) -> Option<Launcher> {
    ui.painter()
        .rect_filled(rect, Rounding::same(RADIO_GRUPO), C_CELDA);
    let ultimo = LAUNCHERS.len() - 1;
    let mut pulsado = None;

    for (i, launcher) in LAUNCHERS.iter().copied().enumerate() {
        let fila = Rect::from_min_size(
            pos2(rect.left(), rect.top() + i as f32 * FILA_ALTO),
            vec2(rect.width(), FILA_ALTO),
        );
        let sense = if habilitado { Sense::click() } else { Sense::hover() };
        let resp = ui.allocate_rect(fila, sense);
        let hover = habilitado && resp.hovered();
        let painter = ui.painter();

        // Resaltado de la fila, respetando las esquinas redondeadas del grupo.
        if hover {
            let r = RADIO_GRUPO;
            let rounding = Rounding {
                nw: if i == 0 { r } else { 0.0 },
                ne: if i == 0 { r } else { 0.0 },
                sw: if i == ultimo { r } else { 0.0 },
                se: if i == ultimo { r } else { 0.0 },
            };
            painter.rect_filled(fila, rounding, C_CELDA_HOVER);
        }
        // Separador con sangría, como en iOS.
        if i < ultimo {
            painter.hline(
                (fila.left() + 16.0)..=fila.right(),
                fila.bottom(),
                Stroke::new(1.0_f32, C_SEPARADOR),
            );
        }
        texto(
            painter,
            pos2(fila.left() + 16.0, fila.center().y),
            Align2::LEFT_CENTER,
            launcher.nombre(),
            fuente(F_REGULAR, 15.0),
            C_ETIQUETA,
            0.0,
        );
        if launcher == actual {
            checkmark(painter, pos2(fila.right() - 22.0, fila.center().y), C_ROJO);
        }
        mano_si(ui, hover);
        if resp.clicked() {
            pulsado = Some(launcher);
        }
    }
    pulsado
}

/// Control segmentado Instalar / Desinstalar (cápsula). Devuelve el modo pulsado, si lo hay.
fn segmentado(ui: &mut egui::Ui, rect: Rect, actual: Modo, habilitado: bool) -> Option<Modo> {
    ui.painter()
        .rect_filled(rect, Rounding::same(rect.height() / 2.0), C_CELDA);
    let interior = rect.shrink(3.0);
    let mitad = interior.width() / 2.0;
    let mut pulsado = None;

    for (i, (modo, etiqueta)) in [(Modo::Instalar, "Instalar"), (Modo::Desinstalar, "Desinstalar")]
        .into_iter()
        .enumerate()
    {
        let seg = Rect::from_min_size(
            pos2(interior.left() + i as f32 * mitad, interior.top()),
            vec2(mitad, interior.height()),
        );
        let sense = if habilitado { Sense::click() } else { Sense::hover() };
        let resp = ui.allocate_rect(seg, sense);
        let hover = habilitado && resp.hovered();
        let activo = actual == modo;

        let painter = ui.painter();
        if activo {
            painter.rect_filled(seg, Rounding::same(seg.height() / 2.0), C_SEGMENTO_ACTIVO);
        } else if hover {
            painter.rect_filled(seg, Rounding::same(seg.height() / 2.0), C_CELDA_HOVER);
        }
        texto(
            painter,
            seg.center(),
            Align2::CENTER_CENTER,
            etiqueta,
            fuente(if activo { F_SEMI } else { F_REGULAR }, 14.0),
            if activo || hover { C_ETIQUETA } else { C_ETIQUETA_2 },
            0.0,
        );
        mano_si(ui, hover && !activo);
        if resp.clicked() {
            pulsado = Some(modo);
        }
    }
    pulsado
}

/// Botón principal: cápsula rellena con el color de acento.
fn boton_principal(ui: &mut egui::Ui, rect: Rect, etiqueta: &str, habilitado: bool) -> egui::Response {
    let sense = if habilitado { Sense::click() } else { Sense::hover() };
    let resp = ui.allocate_rect(rect, sense);
    let hover = habilitado && resp.hovered();
    let pulsado = habilitado && resp.is_pointer_button_down_on();
    let fill = if !habilitado {
        C_CELDA
    } else if pulsado {
        C_ROJO_PULSADO
    } else if hover {
        C_ROJO_HOVER
    } else {
        C_ROJO
    };
    let painter = ui.painter();
    painter.rect_filled(rect, Rounding::same(rect.height() / 2.0), fill);
    texto(
        painter,
        rect.center(),
        Align2::CENTER_CENTER,
        etiqueta,
        fuente(F_SEMI, 16.0),
        if habilitado { C_ETIQUETA } else { C_ETIQUETA_3 },
        0.0,
    );
    mano_si(ui, hover);
    resp
}

/// Enlace de texto: azul y subrayado al pasar el cursor.
fn enlace(ui: &mut egui::Ui, pos: Pos2, align: Align2, t: &str, color_normal: Color32) -> egui::Response {
    let painter = ui.painter().clone();
    let galley = painter
        .ctx()
        .fonts(|f| f.layout_no_wrap(t.to_owned(), fuente(F_SEMI, 13.0), color_normal));
    let rect = align.anchor_size(pos, galley.size());
    let resp = ui.allocate_rect(rect.expand(2.0), Sense::click());
    let color = if resp.hovered() { C_ENLACE_HOVER } else { color_normal };
    painter.galley_with_override_text_color(rect.min, galley, color);
    if resp.hovered() {
        painter.hline(rect.x_range(), rect.bottom() - 1.0, Stroke::new(1.0_f32, color));
    }
    mano_si(ui, resp.hovered());
    resp
}
// ---------------------------------------------------------------------------
// Aplicación
// ---------------------------------------------------------------------------
struct SpgApp {
    banner: Option<TextureHandle>,
    /// Logo de Rust de la barra de título.
    icono_barra: Option<TextureHandle>,
    launcher: Launcher,
    modo: Modo,
    /// Si el modpack está instalado (para el texto de ayuda).
    instalado: bool,
    /// Resultado de la última operación correcta, mostrado en la línea de estado.
    aviso: Option<&'static str>,
    /// Operación en curso: modo ejecutado + canal por el que llega el resultado.
    tarea: Option<(Modo, Receiver<Result<(), String>>)>,
}

impl SpgApp {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        #[cfg(windows)]
        redondear_ventana(cc);
        configurar_fuentes(&cc.egui_ctx);
        let modo = logic::detectar_estado_inicial();
        Self {
            icono_barra: cargar_icono_rust(&cc.egui_ctx),
            banner: cargar_banner(&cc.egui_ctx, vec2(PANEL_IZQ, CONTENIDO_ALTO - PIE_ALTO)),
            launcher: Launcher::Minecraft,
            modo,
            instalado: modo == Modo::Desinstalar,
            aviso: None,
            tarea: None,
        }
    }

    fn iniciar_operacion(&mut self) {
        let modo = self.modo;
        let launcher = self.launcher;
        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || {
            let resultado = match (launcher, modo) {
                (Launcher::Minecraft, Modo::Instalar) => logic::instalar_modpack(),
                (Launcher::Minecraft, Modo::Desinstalar) => logic::desinstalar_modpack(),
                (Launcher::PolyMc, Modo::Instalar) => logic::instalar_polymc(),
                (Launcher::PolyMc, Modo::Desinstalar) => logic::desinstalar_polymc(),
                (Launcher::Prism, Modo::Instalar) => logic::instalar_prism(),
                (Launcher::Prism, Modo::Desinstalar) => logic::desinstalar_prism(),
            };
            let _ = tx.send(resultado);
        });
        self.aviso = None;
        self.tarea = Some((modo, rx));
    }

    fn revisar_operacion(&mut self) {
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
            // Sin ventana de "Completado": el resultado se muestra en la línea de estado
            // y la selección pasa a la acción contraria.
            Ok(()) => match modo {
                Modo::Instalar => {
                    self.aviso = Some("Modpack instalado correctamente.");
                    self.instalado = true;
                    self.modo = Modo::Desinstalar;
                }
                Modo::Desinstalar => {
                    self.aviso = Some("Modpack desinstalado correctamente.");
                    self.instalado = false;
                    self.modo = Modo::Instalar;
                }
            },
            Err(e) => mostrar_dialogo("Error", &e, rfd::MessageLevel::Error),
        }
    }

    /// Barra de título propia: icono, título, y botones de minimizar y cerrar.
    /// Se puede arrastrar para mover la ventana.
    fn barra_titulo(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        let painter = ui.painter().clone();
        let barra = Rect::from_min_size(Pos2::ZERO, vec2(ANCHO, BARRA_ALTO));
        painter.rect_filled(barra, Rounding::ZERO, C_FONDO);
        painter.hline(barra.x_range(), barra.bottom() - 0.5, Stroke::new(1.0_f32, C_SEPARADOR));

        let ancho_boton = 46.0;
        let cerrar = Rect::from_min_size(pos2(ANCHO - ancho_boton, 0.0), vec2(ancho_boton, BARRA_ALTO));
        let minimizar = Rect::from_min_size(pos2(cerrar.left() - ancho_boton, 0.0), vec2(ancho_boton, BARRA_ALTO));

        // Zona de arrastre (todo menos los botones).
        let arrastre = ui.allocate_rect(
            Rect::from_min_max(barra.min, pos2(minimizar.left(), barra.bottom())),
            Sense::click_and_drag(),
        );
        if arrastre.drag_started() {
            ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);
        }

        // Icono y título.
        let icono = Rect::from_center_size(pos2(14.0 + 9.0, barra.center().y), vec2(18.0, 18.0));
        if let Some(t) = &self.icono_barra {
            painter.image(
                t.id(),
                icono,
                Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
                Color32::WHITE,
            );
        }
        texto(
            &painter,
            pos2(icono.right() + 6.0, barra.center().y),
            Align2::LEFT_CENTER,
            TITULO,
            fuente(F_SEMI, 13.0),
            C_ETIQUETA_2,
            0.0,
        );

        // Minimizar.
        let resp = ui.allocate_rect(minimizar, Sense::click());
        if resp.hovered() {
            painter.rect_filled(minimizar, Rounding::ZERO, C_CELDA_HOVER);
        }
        let c = minimizar.center();
        let color = if resp.hovered() { C_ETIQUETA } else { C_ETIQUETA_2 };
        painter.hline((c.x - 5.0)..=(c.x + 5.0), c.y, Stroke::new(1.2_f32, color));
        if resp.clicked() {
            ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true));
        }

        // Cerrar (rojo al pasar el cursor, como en Windows).
        let resp = ui.allocate_rect(cerrar, Sense::click());
        if resp.hovered() {
            painter.rect_filled(cerrar, Rounding::ZERO, C_ROJO);
        }
        let c = cerrar.center();
        let color = if resp.hovered() { C_ETIQUETA } else { C_ETIQUETA_2 };
        let s = Stroke::new(1.2_f32, color);
        painter.line_segment([c + vec2(-5.0, -5.0), c + vec2(5.0, 5.0)], s);
        painter.line_segment([c + vec2(-5.0, 5.0), c + vec2(5.0, -5.0)], s);
        if resp.clicked() {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
    }

    fn dibujar(&mut self, ui: &mut egui::Ui) {
        let painter = ui.painter().clone();
        let ocupado = self.tarea.is_some();
        painter.rect_filled(
            Rect::from_min_size(Pos2::ZERO, vec2(ANCHO, ALTO)),
            Rounding::ZERO,
            C_FONDO,
        );
        self.barra_titulo(ui);

        // --- Panel izquierdo: banner.png cubriendo todo el panel ----------------
        let izq = Rect::from_min_size(pos2(0.0, BARRA_ALTO), vec2(PANEL_IZQ, CONTENIDO_ALTO - PIE_ALTO));
        match &self.banner {
            Some(t) => {
                let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
                painter.image(t.id(), izq, uv, Color32::WHITE);
            }
            None => {
                // Sin banner.png: hueco oscuro con un aviso.
                painter.rect_filled(izq, Rounding::ZERO, C_CELDA);
                texto(
                    &painter,
                    izq.center(),
                    Align2::CENTER_CENTER,
                    "Falta data/assets/banner.png",
                    fuente(F_REGULAR, 13.0),
                    C_ETIQUETA_3,
                    0.0,
                );
            }
        }
        // --- Panel derecho: opciones ----------------------------------------
        let der = Rect::from_min_max(pos2(PANEL_IZQ, BARRA_ALTO), pos2(ANCHO, ALTO - PIE_ALTO));
        // Separador fino entre los dos paneles (mismo fondo).
        painter.vline(der.left(), der.y_range(), Stroke::new(1.0_f32, C_SEPARADOR));
        let x0 = der.left() + PADDING;
        let ancho = der.width() - 2.0 * PADDING;

        let alto_lista = LAUNCHERS.len() as f32 * FILA_ALTO;
        let alto_bloque = 22.0 + alto_lista + 24.0 + 22.0 + 40.0 + 18.0 + 18.0 + 16.0 + 48.0;
        let mut y = der.top() + (der.height() - alto_bloque) / 2.0 + 8.0;

        cabecera(&painter, pos2(x0 + SANGRIA, y), "LAUNCHER");
        y += 22.0;
        let lista = Rect::from_min_size(pos2(x0, y), vec2(ancho, alto_lista));
        if let Some(l) = lista_launchers(ui, lista, self.launcher, !ocupado) {
            if l != self.launcher {
                // Cada launcher tiene su propia instalación: se propone la acción que toque.
                self.launcher = l;
                self.instalado = l.instalado();
                self.modo = if self.instalado { Modo::Desinstalar } else { Modo::Instalar };
            }
            self.aviso = None;
        }
        y += alto_lista + 24.0;

        cabecera(&painter, pos2(x0 + SANGRIA, y), "ACCIÓN");
        y += 22.0;
        let seg = Rect::from_min_size(pos2(x0, y), vec2(ancho, 40.0));
        if let Some(m) = segmentado(ui, seg, self.modo, !ocupado) {
            self.modo = m;
            self.aviso = None;
        }
        y += 40.0 + 18.0;

        // Línea de estado.
        let ayuda = match (&self.tarea, self.modo) {
            (Some((Modo::Instalar, _)), _) => "Instalando, por favor espera...",
            (Some((Modo::Desinstalar, _)), _) => "Desinstalando, por favor espera...",
            (None, _) if !self.launcher.soportado() => "Disponible próximamente.",
            (None, _) if self.aviso.is_some() => self.aviso.unwrap_or_default(),
            (None, Modo::Instalar) if self.instalado => "Ya está instalado: se reinstalará.",
            (None, Modo::Instalar) => match self.launcher {
                Launcher::PolyMc => "Se instalará en %appdata%\\PolyMC\\instances\\SPG_5.2",
                Launcher::Prism => "Se instalará en %appdata%\\PrismLauncher\\instances\\SPG_5.2",
                _ => "Se instalará en %appdata%\\.minecraft",
            },
            (None, Modo::Desinstalar) if !self.instalado => "No se ha detectado el modpack instalado.",
            (None, Modo::Desinstalar) => match self.launcher {
                Launcher::PolyMc | Launcher::Prism => "Se borrará la instancia SPG_5.2 entera y su icono.",
                _ => "Se eliminarán todas las configuraciones.",
            },
        };
        let fila = Rect::from_min_size(pos2(x0 + SANGRIA, y), vec2(ancho - SANGRIA, 18.0));
        let exito = !ocupado && self.aviso.is_some() && self.launcher.soportado();
        let mut x_texto = fila.left();
        if ocupado {
            let r = Rect::from_center_size(pos2(fila.left() + 7.0, fila.center().y), vec2(14.0, 14.0));
            ui.put(r, egui::Spinner::new().size(14.0).color(C_ETIQUETA_2));
            x_texto += 22.0;
        } else if exito {
            let c = pos2(fila.left() + 8.0, fila.center().y);
            painter.circle_filled(c, 8.0, C_VERDE);
            painter.add(Shape::line(
                vec![c + vec2(-3.6, 0.2), c + vec2(-1.0, 2.8), c + vec2(3.8, -2.6)],
                Stroke::new(1.8_f32, Color32::WHITE),
            ));
            x_texto += 24.0;
        }
        texto(
            &painter,
            pos2(x_texto, fila.center().y),
            Align2::LEFT_CENTER,
            ayuda,
            fuente(F_REGULAR, 13.0),
            if exito { C_VERDE } else { C_ETIQUETA_2 },
            0.0,
        );
        y = fila.bottom() + 16.0;

        // Botón principal.
        let principal = Rect::from_min_size(pos2(x0, y), vec2(ancho, 48.0));
        let etiqueta_boton = match (ocupado, self.modo) {
            (true, _) => "Procesando...",
            (false, Modo::Instalar) => "Instalar Modpack",
            (false, Modo::Desinstalar) => "Desinstalar Modpack",
        };
        // Botón en gris y sin poder pulsarse si el launcher no está disponible
        // o si se quiere desinstalar y no se ha detectado el modpack.
        let nada_que_desinstalar = self.modo == Modo::Desinstalar && !self.instalado;
        let puede = !ocupado && self.launcher.soportado() && !nada_que_desinstalar;
        if boton_principal(ui, principal, etiqueta_boton, puede).clicked() {
            self.iniciar_operacion();
        }

        // --- Pie de página de lado a lado, con el mismo fondo que la app ---------
        let pie = Rect::from_min_max(pos2(0.0, ALTO - PIE_ALTO), pos2(ANCHO, ALTO));
        painter.hline(pie.x_range(), pie.top(), Stroke::new(1.0_f32, C_SEPARADOR));
        let pie_centro = pie.center().y;
        if enlace(ui, pos2(24.0, pie_centro), Align2::LEFT_CENTER, WEB, C_ETIQUETA_2).clicked() {
            abrir_web();
        }
        texto(
            &painter,
            pos2(ANCHO - 24.0, pie_centro),
            Align2::RIGHT_CENTER,
            &format!("v{APP_VERSION}"),
            fuente(F_SEMI, 13.0),
            C_ETIQUETA_2,
            0.0,
        );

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

impl eframe::App for SpgApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.revisar_operacion();
        if self.tarea.is_some() {
            ctx.request_repaint_after(Duration::from_millis(50));
        }
        egui::CentralPanel::default()
            .frame(egui::Frame::none().fill(C_FONDO))
            .show(ctx, |ui| self.dibujar(ui));
    }

    /// Fondo opaco: el de eframe por defecto es semitransparente y en Windows 10 dejaba
    /// ver el escritorio a través de cualquier zona sin pintar.
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        egui::Rgba::from(C_FONDO).to_array()
    }
}

fn main() -> eframe::Result<()> {
    let mut viewport = egui::ViewportBuilder::default()
        .with_title(TITULO)
        .with_inner_size([ANCHO, ALTO])
        // Tamaño fijo sin min/max: en Windows 10 la combinación de ventana sin bordes,
        // redimensionable y con min = max dejaba el área de dibujo descuadrada.
        .with_resizable(false)
        .with_decorations(false)
        .with_maximize_button(false);
    if let Some(icono) = cargar_icono_ventana() {
        viewport = viewport.with_icon(Arc::new(icono));
    }

    let options = eframe::NativeOptions {
        viewport,
        centered: true,
        ..Default::default()
    };

    eframe::run_native(
        TITULO,
        options,
        Box::new(|cc| Ok(Box::new(SpgApp::new(cc)))),
    )
}
