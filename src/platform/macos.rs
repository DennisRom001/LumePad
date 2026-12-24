use iced::futures::channel::mpsc::{self, UnboundedReceiver, UnboundedSender};
use objc2::{
    ffi::class_addMethod,
    msg_send,
    rc::Retained,
    runtime::{AnyClass, AnyObject, Imp, Sel},
    sel,
};
use objc2_foundation::{NSAppleEventDescriptor, NSAppleEventManager, NSArray, NSURL};
use std::{
    path::{Path, PathBuf},
    sync::OnceLock,
};

/// APFS no distingue mayúsculas de minúsculas en su configuración habitual.
pub fn path_key(path: &Path) -> String {
    path.to_string_lossy().to_lowercase()
}

pub const EMOJI_FONT: &str = "Apple Color Emoji";

pub fn allow_focus() {}

static REQUESTS: OnceLock<UnboundedSender<super::Request>> = OnceLock::new();

/// Finder entrega los archivos al delegado de la aplicación, y el de winit no los atiende.
extern "C-unwind" fn open_urls(
    _: *const AnyObject,
    _: Sel,
    _: *const AnyObject,
    urls: *const NSArray<NSURL>,
) {
    // SAFETY: AppKit entrega una lista válida durante la llamada.
    let Some(urls) = (unsafe { urls.as_ref() }) else {
        return;
    };
    let files = urls
        .iter()
        .filter_map(|url| Some(PathBuf::from(url.path()?.to_string())))
        .collect();
    if let Some(requests) = REQUESTS.get() {
        let _ = requests.unbounded_send(super::Request::Open(files));
    }
}

const CANCEL: usize = 0;
const NOW: usize = 1;

/// ⌘Q terminaría el proceso sin guardar lo último que se escribió: se cierra como la ventana.
extern "C-unwind" fn should_terminate(_: *const AnyObject, _: Sel, _: *const AnyObject) -> usize {
    // Al apagar o cerrar la sesión no se responde que no: macOS lo cancelaría todo.
    let reason = u32::from_be_bytes(*b"why?");
    let shutdown = NSAppleEventManager::sharedAppleEventManager()
        .currentAppleEvent()
        .is_some_and(|event| {
            // SAFETY: recibe un código de cuatro letras y devuelve un descriptor o nada.
            let found: Option<Retained<NSAppleEventDescriptor>> =
                unsafe { msg_send![&*event, attributeDescriptorForKeyword: reason] };
            found.is_some()
        });
    let sent = REQUESTS
        .get()
        .is_some_and(|r| r.unbounded_send(super::Request::Quit).is_ok());
    if sent && !shutdown {
        CANCEL
    } else {
        NOW
    }
}

/// Lo que pide el sistema a la app abierta. Se llama con el bucle de eventos ya creado.
pub fn requests() -> UnboundedReceiver<super::Request> {
    let (send, receive) = mpsc::unbounded();
    let class = AnyClass::get(c"WinitApplicationDelegate");
    if let (Some(class), Ok(())) = (class, REQUESTS.set(send)) {
        let class = std::ptr::from_ref(class).cast_mut();
        type Open =
            extern "C-unwind" fn(*const AnyObject, Sel, *const AnyObject, *const NSArray<NSURL>);
        type Quit = extern "C-unwind" fn(*const AnyObject, Sel, *const AnyObject) -> usize;
        // SAFETY: cada función tiene los argumentos que declara su firma de Objective-C.
        unsafe {
            let open = std::mem::transmute::<Open, Imp>(open_urls);
            class_addMethod(class, sel!(application:openURLs:), open, c"v@:@@".as_ptr());
            let quit = std::mem::transmute::<Quit, Imp>(should_terminate);
            let name = sel!(applicationShouldTerminate:);
            class_addMethod(class, name, quit, c"Q@:@".as_ptr());
        }
    }
    receive
}
