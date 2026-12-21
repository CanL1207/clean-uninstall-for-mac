//! AppKit shell and a non-persistent WKWebView. All application logic runs in
//! Rust. The view is embedded in the executable and cannot navigate to the web.
use crate::{
    catalog::{self, PRODUCT},
    controller::{Action, Model},
};
use block2::DynBlock;
use dispatch2::DispatchQueue;
use objc2::{
    DefinedClass, MainThreadOnly, define_class, msg_send,
    rc::Retained,
    runtime::{ProtocolObject, Sel},
    sel,
};
use objc2_app_kit::*;
use objc2_foundation::{
    MainThreadMarker, NSArray, NSNotification, NSObject, NSObjectProtocol, NSPoint, NSRect, NSSize,
    NSString, NSURL, ns_string,
};
use objc2_web_kit::*;
use serde_json::{Value, json};
use std::{
    cell::{Cell, OnceCell, RefCell},
    path::PathBuf,
};

thread_local! {static APP:OnceCell<Retained<Delegate>>=const{OnceCell::new()};}

pub fn post(f: impl FnOnce(&Delegate) + Send + 'static) {
    DispatchQueue::main().exec_async(move || {
        APP.with(|root| {
            if let Some(delegate) = root.get() {
                f(delegate)
            }
        })
    });
}

#[derive(Default)]
pub struct Ivars {
    pub window: OnceCell<Retained<NSWindow>>,
    view: OnceCell<Retained<DropView>>,
    pub model: RefCell<Model>,
    pub busy: Cell<bool>,
    pub ready: Cell<bool>,
    pub modal: Cell<bool>,
}

fn dropped(sender: &ProtocolObject<dyn NSDraggingInfo>) -> Option<PathBuf> {
    let s = sender
        .draggingPasteboard()
        .stringForType(unsafe { NSPasteboardTypeFileURL })?;
    let url = NSURL::URLWithString(&s)?;
    if !url.isFileURL() {
        return None;
    }
    url.to_file_path()
        .filter(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("app")))
}

define_class!(
    // SAFETY: no additional stored state or custom deallocation. WKWebView's
    // designated initializer is used, and AppKit always calls these on main.
    #[unsafe(super(WKWebView))]
    #[thread_kind=MainThreadOnly]
    struct DropView;
    impl DropView {
        #[unsafe(method(draggingEntered:))]
        fn dragging_entered(&self,sender:&ProtocolObject<dyn NSDraggingInfo>)->NSDragOperation {
            if dropped(sender).is_some() {
                post(|d|d.emit(json!({"type":"drop","show":true})));
                NSDragOperation::Copy
            } else {NSDragOperation::None}
        }
        #[unsafe(method(draggingUpdated:))]
        fn dragging_updated(&self,sender:&ProtocolObject<dyn NSDraggingInfo>)->NSDragOperation {
            if dropped(sender).is_some(){NSDragOperation::Copy}else{NSDragOperation::None}
        }
        #[unsafe(method(draggingExited:))]
        fn dragging_exited(&self,_sender:Option<&ProtocolObject<dyn NSDraggingInfo>>){
            post(|d|d.emit(json!({"type":"drop","show":false})));
        }
        #[unsafe(method(prepareForDragOperation:))]
        fn prepare_for_drag(&self,sender:&ProtocolObject<dyn NSDraggingInfo>)->bool {dropped(sender).is_some()}
        #[unsafe(method(performDragOperation:))]
        fn perform_drag(&self,sender:&ProtocolObject<dyn NSDraggingInfo>)->bool {
            let path=dropped(sender);
            let accepted=path.is_some();
            post(move|d|{
                d.emit(json!({"type":"drop","show":false}));
                if let Some(path)=path {d.import(path);}
            });
            accepted
        }
    }
);

define_class!(
    // SAFETY: NSObject has no additional subclass invariants. All callbacks,
    // AppKit objects and interior mutable UI state are confined to main.
    #[unsafe(super(NSObject))]
    #[thread_kind=MainThreadOnly]
    #[ivars=Ivars]
    pub struct Delegate;

    unsafe impl NSObjectProtocol for Delegate {}
    unsafe impl NSApplicationDelegate for Delegate {
        #[unsafe(method(applicationDidFinishLaunching:))]
        fn finished(&self,_:&NSNotification) {self.start();}
        #[unsafe(method(application:openURLs:))]
        fn open_urls(&self,_:&NSApplication,urls:&NSArray<NSURL>){
            if let Some(path)=urls.iter().find_map(|u|if u.isFileURL(){u.to_file_path()}else{None}) {self.import(path);}
        }
        #[unsafe(method(applicationShouldTerminateAfterLastWindowClosed:))]
        fn last_closed(&self,_:&NSApplication)->bool{true}
        #[unsafe(method(applicationShouldTerminate:))]
        fn should_quit(&self,_:&NSApplication)->NSApplicationTerminateReply{
            if self.can_close(){NSApplicationTerminateReply::TerminateNow}else{NSApplicationTerminateReply::TerminateCancel}
        }
    }
    unsafe impl NSWindowDelegate for Delegate {
        #[unsafe(method(windowShouldClose:))]
        fn should_close(&self,_:&NSWindow)->bool{self.can_close()}
    }
    unsafe impl WKScriptMessageHandler for Delegate {
        #[unsafe(method(userContentController:didReceiveScriptMessage:))]
        fn receive_message(&self,_:&WKUserContentController,message:&WKScriptMessage) {
            let Some(view)=self.ivars().view.get() else {return};
            // SAFETY: WKScriptMessage was delivered by WebKit on main.
            if !unsafe{message.frameInfo().isMainFrame()} || !unsafe{message.webView()}.is_some_and(|w|std::ptr::eq::<WKWebView>(&*w,&***view)) {return;}
            let Ok(body)=unsafe{message.body()}.downcast::<NSString>() else {return};
            if body.len()>65536 {return;}
            let raw=body.to_string();
            if let Ok(action)=serde_json::from_str::<Action>(&raw) {
                // Avoid nested WebKit IPC when a native alert runs a modal loop.
                post(move|d|d.act(action));
            }
        }
    }
    unsafe impl WKNavigationDelegate for Delegate {
        #[unsafe(method(webView:decidePolicyForNavigationAction:decisionHandler:))]
        fn policy(&self,_:&WKWebView,action:&WKNavigationAction,decision:&DynBlock<dyn Fn(WKNavigationActionPolicy)>) {
            let local=unsafe{action.request()}.URL().and_then(|url|url.absoluteString()).is_some_and(|url|url.to_string()=="about:blank");
            decision.call((if local{WKNavigationActionPolicy::Allow}else{WKNavigationActionPolicy::Cancel},));
        }
        #[unsafe(method(webViewWebContentProcessDidTerminate:))]
        fn content_terminated(&self,_:&WKWebView){self.load_page();}
    }

    impl Delegate {
        #[unsafe(method(menuCommand:))]
        fn menu_command(&self,sender:&NSMenuItem){
            if self.ivars().busy.get() || self.ivars().modal.get(){return;}
            match sender.tag(){
                1=>self.act(Action::Choose),
                2=>self.act(Action::Refresh),
                3=>self.emit(json!({"type":"shortcut","key":"find"})),
                4=>self.emit(json!({"type":"shortcut","key":"history"})),
                5=>self.emit(json!({"type":"shortcut","key":"help"})),
                _=>(),
            }
        }
    }
);

impl Delegate {
    fn start(&self) {
        let mtm = self.mtm();
        let app = NSApplication::sharedApplication(mtm);
        app.setActivationPolicy(NSApplicationActivationPolicy::Regular);
        self.menus(&app);
        let mut size = NSSize::new(1060.0, 732.0);
        if let Some(screen) = NSScreen::mainScreen(mtm) {
            let avail = screen.visibleFrame().size;
            size.width = size.width.min((avail.width - 50.0).max(840.0));
            size.height = size.height.min((avail.height - 50.0).max(570.0));
        }
        // Keep WebKit below the native title bar. With full-size content, a
        // focused web view consumes mouse-down events in the drag area.
        let mask = NSWindowStyleMask::Titled
            | NSWindowStyleMask::Closable
            | NSWindowStyleMask::Miniaturizable
            | NSWindowStyleMask::Resizable;
        let rect = NSWindow::contentRectForFrameRect_styleMask(
            NSRect::new(NSPoint::ZERO, size),
            mask,
            mtm,
        );
        // SAFETY: ownership under ARC requires disabling release-on-close.
        let window = unsafe {
            let w = NSWindow::initWithContentRect_styleMask_backing_defer(
                NSWindow::alloc(mtm),
                rect,
                mask,
                NSBackingStoreType::Buffered,
                false,
            );
            w.setReleasedWhenClosed(false);
            w
        };
        window.setTitle(&NSString::from_str(PRODUCT));
        window.setMinSize(NSSize::new(840.0, 570.0));
        window.setDelegate(Some(ProtocolObject::from_ref(self)));
        window.center();
        #[cfg(not(debug_assertions))]
        window.setFrameAutosaveName(ns_string!("MainWindow"));
        // SAFETY: the controller retains this delegate for the duration of the
        // application. No file read permissions, persistent storage or remote URL.
        let web: Retained<DropView> = unsafe {
            let conf = WKWebViewConfiguration::new(mtm);
            conf.setWebsiteDataStore(&WKWebsiteDataStore::nonPersistentDataStore(mtm));
            conf.userContentController()
                .addScriptMessageHandler_name(ProtocolObject::from_ref(self), ns_string!("clean"));
            let web: Retained<DropView> =
                msg_send![DropView::alloc(mtm),initWithFrame:rect,configuration:&*conf];
            web.setNavigationDelegate(Some(ProtocolObject::from_ref(self)));
            web.setAllowsLinkPreview(false);
            web.setAllowsBackForwardNavigationGestures(false);
            web.registerForDraggedTypes(&NSArray::from_slice(&[NSPasteboardTypeFileURL]));
            web
        };
        web.setAutoresizingMask(
            NSAutoresizingMaskOptions::ViewWidthSizable
                | NSAutoresizingMaskOptions::ViewHeightSizable,
        );
        window.setContentView(Some(&web));
        window.setInitialFirstResponder(Some(&web));
        let _ = self.ivars().view.set(web);
        let _ = self.ivars().window.set(window.clone());
        self.load_page();
        window.makeKeyAndOrderFront(None);
        #[allow(deprecated)]
        app.activateIgnoringOtherApps(true);
    }
    fn load_page(&self) {
        let Some(view) = self.ivars().view.get() else {
            return;
        };
        self.ivars().ready.set(false);
        let html = include_str!("../ui/index.html")
            .replace("/*__STYLE__*/", include_str!("../ui/style.css"))
            .replace("/*__JS__*/", include_str!("../ui/app.js"));
        unsafe {
            view.loadHTMLString_baseURL(&NSString::from_str(&html), None);
        }
    }
    pub fn emit(&self, payload: Value) {
        if !self.ivars().ready.get() {
            return;
        }
        let Some(web) = self.ivars().view.get() else {
            return;
        };
        let js = format!("window.receive({payload});void 0");
        unsafe {
            web.evaluateJavaScript_completionHandler(&NSString::from_str(&js), None);
        }
    }
    pub fn toast(&self, msg: impl Into<String>) {
        self.emit(json!({"type":"toast","text":msg.into()}));
    }
    fn can_close(&self) -> bool {
        if self.ivars().busy.get() {
            self.toast("正在处理文件，请等待完成或先点停止。");
            return false;
        }
        !self.ivars().modal.get()
    }
    pub fn choose(&self) -> Option<PathBuf> {
        let panel = NSOpenPanel::openPanel(self.mtm());
        panel.setMessage(Some(ns_string!("选择要检查的 .app 应用程序")));
        panel.setPrompt(Some(ns_string!("添加")));
        panel.setCanChooseFiles(true);
        panel.setCanChooseDirectories(false);
        panel.setTreatsFilePackagesAsDirectories(false);
        panel.setResolvesAliases(false);
        panel.setAllowsMultipleSelection(false);
        #[allow(deprecated)]
        panel.setAllowedFileTypes(Some(&NSArray::from_slice(&[ns_string!("app")])));
        panel.setDirectoryURL(NSURL::from_file_path("/Applications").as_deref());
        self.ivars().modal.set(true);
        let ok = panel.runModal() == NSModalResponseOK;
        self.ivars().modal.set(false);
        if ok {
            panel.URLs().firstObject().and_then(|u| u.to_file_path())
        } else {
            None
        }
    }
    pub fn confirm(&self, title: &str, explanation: &str, label: &str, destructive: bool) -> bool {
        let alert = NSAlert::new(self.mtm());
        alert.setMessageText(&NSString::from_str(title));
        alert.setInformativeText(&NSString::from_str(explanation));
        alert.setAlertStyle(if destructive {
            NSAlertStyle::Warning
        } else {
            NSAlertStyle::Informational
        });
        let cancel = alert.addButtonWithTitle(ns_string!("取消"));
        cancel.setKeyEquivalent(ns_string!("\r"));
        let action = alert.addButtonWithTitle(&NSString::from_str(label));
        action.setKeyEquivalent(ns_string!(""));
        action.setHasDestructiveAction(destructive);
        self.ivars().modal.set(true);
        let result = alert.runModal() == NSAlertSecondButtonReturn;
        self.ivars().modal.set(false);
        result
    }
    fn menus(&self, app: &NSApplication) {
        let mtm = self.mtm();
        let bar = NSMenu::new(mtm);
        let submenu = |title: &str| {
            let child = NSMenu::initWithTitle(NSMenu::alloc(mtm), &NSString::from_str(title));
            let item = NSMenuItem::new(mtm);
            item.setSubmenu(Some(&child));
            bar.addItem(&item);
            child
        };
        let add = |menu: &NSMenu, title: &str, action: Sel, key: &str, tag: isize| {
            let item = unsafe {
                menu.addItemWithTitle_action_keyEquivalent(
                    &NSString::from_str(title),
                    Some(action),
                    &NSString::from_str(key),
                )
            };
            if tag > 0 {
                item.setTag(tag);
                unsafe { item.setTarget(Some(self)) };
            }
        };
        let separator = |m: &NSMenu| m.addItem(&NSMenuItem::separatorItem(mtm));
        let product = submenu(PRODUCT);
        add(
            &product,
            &format!("关于 {}", catalog::PRODUCT),
            sel!(orderFrontStandardAboutPanel:),
            "",
            0,
        );
        separator(&product);
        add(&product, "隐藏窗口", sel!(hide:), "h", 0);
        add(
            &product,
            "退出 clean uninstall for mac",
            sel!(terminate:),
            "q",
            0,
        );
        let file = submenu("文件");
        add(&file, "添加应用…", sel!(menuCommand:), "o", 1);
        add(&file, "刷新应用列表", sel!(menuCommand:), "r", 2);
        add(&file, "卸载记录", sel!(menuCommand:), "y", 4);
        separator(&file);
        add(&file, "关闭窗口", sel!(performClose:), "w", 0);
        let edit = submenu("编辑");
        add(&edit, "撤销输入", sel!(undo:), "z", 0);
        separator(&edit);
        add(&edit, "剪切", sel!(cut:), "x", 0);
        add(&edit, "复制", sel!(copy:), "c", 0);
        add(&edit, "粘贴", sel!(paste:), "v", 0);
        add(&edit, "全选", sel!(selectAll:), "a", 0);
        separator(&edit);
        add(&edit, "搜索应用", sel!(menuCommand:), "f", 3);
        let windows = submenu("窗口");
        add(&windows, "最小化", sel!(performMiniaturize:), "m", 0);
        add(&windows, "缩放", sel!(performZoom:), "", 0);
        app.setWindowsMenu(Some(&windows));
        let help = submenu("帮助");
        add(&help, "使用说明与权限", sel!(menuCommand:), "/", 5);
        app.setHelpMenu(Some(&help));
        app.setMainMenu(Some(&bar));
    }
}

pub fn run() {
    let mtm = MainThreadMarker::new().expect("AppKit requires the main thread");
    let app = NSApplication::sharedApplication(mtm);
    let object = Delegate::alloc(mtm).set_ivars(Ivars::default());
    let delegate: Retained<Delegate> = unsafe { msg_send![super(object), init] };
    app.setDelegate(Some(ProtocolObject::from_ref(&*delegate)));
    APP.with(|root| {
        let _ = root.set(delegate);
    });
    app.run();
}
