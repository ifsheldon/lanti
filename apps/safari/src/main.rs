//! The browser extension's shell for Safari. Safari takes an extension only from an app: from an
//! app extension (`Contents/PlugIns/*.appex`), whose resources are the extension's own files
//! (`extension/build.sh`, put there by `scripts/bundle-macos.sh`). Safari runs those itself; this
//! program only has to be there and answer the system.
//!
//! The extension talks to the app as in the other browsers, over the connector's local server, so
//! nothing is said through here.

#[cfg(target_os = "macos")]
mod shell {
    use objc2::{ClassType, define_class};
    use objc2_foundation::{NSExtensionContext, NSExtensionRequestHandling, NSObject, NSObjectProtocol};

    define_class!(
        /// Named in the app extension's Info.plist (`NSExtensionPrincipalClass`): it's asked when
        /// the extension sends its app a message, which ours never does.
        // SAFETY: NSObject has no requirements of its subclasses, and this has no Drop.
        #[unsafe(super(NSObject))]
        #[name = "ExtensionHandler"]
        struct Handler;

        unsafe impl NSObjectProtocol for Handler {}

        unsafe impl NSExtensionRequestHandling for Handler {
            #[unsafe(method(beginRequestWithExtensionContext:))]
            fn begin(&self, context: &NSExtensionContext) {
                // SAFETY: no items and no completion handler, which the method allows.
                unsafe { context.completeRequestReturningItems_completionHandler(None, None) };
            }
        }
    );

    #[link(name = "Foundation", kind = "framework")]
    unsafe extern "C" {
        /// An app extension's entry point: it serves the system's requests and doesn't return.
        fn NSExtensionMain(argc: i32, argv: *const *const std::ffi::c_char) -> i32;
    }

    pub fn run() -> i32 {
        // The class is known to the system from its first use on.
        let _ = Handler::class();
        // SAFETY: the system's own entry point, which reads its arguments from the process.
        unsafe { NSExtensionMain(0, std::ptr::null()) }
    }
}

fn main() {
    #[cfg(target_os = "macos")]
    std::process::exit(shell::run());
}
