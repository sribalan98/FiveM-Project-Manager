use dioxus::prelude::*;
use tw_merge::tw_merge;

#[component]
pub fn Dialog(
    open: bool,
    title: String,
    #[props(default)] description: Option<String>,
    on_close: EventHandler<()>,
    children: Element,
) -> Element {
    if !open {
        return rsx! {};
    }

    rsx! {
        div {
            class: "fixed inset-0 z-50 flex items-center justify-center bg-black/70 backdrop-blur-xs p-4",
            onclick: move |_| on_close.call(()),
            div {
                class: "w-full max-w-xl rounded-xl border border-zinc-800 bg-zinc-950 p-6 shadow-2xl",
                onclick: move |evt| evt.stop_propagation(),
                div { class: "mb-4 flex items-start justify-between gap-4",
                    div {
                        h2 { class: "text-lg font-semibold text-zinc-50", "{title}" }
                        if let Some(desc) = description {
                            p { class: "mt-1 text-xs text-zinc-400", "{desc}" }
                        }
                    }
                    button {
                        r#type: "button",
                        class: "rounded-md px-2 py-1 text-zinc-400 hover:bg-zinc-800 hover:text-zinc-100 cursor-pointer",
                        onclick: move |_| on_close.call(()),
                        "x"
                    }
                }
                {children}
            }
        }
    }
}

#[component]
pub fn DialogFooter(#[props(default)] class: String, children: Element) -> Element {
    let merged = tw_merge!("mt-5 flex items-center justify-end gap-2", class);
    rsx! {
        div { class: "{merged}", {children} }
    }
}
