use dioxus::prelude::*;
use tw_merge::tw_merge;

#[component]
pub fn TabsList(#[props(default)] class: String, children: Element) -> Element {
    let merged = tw_merge!(
        "inline-flex items-center gap-1 rounded-lg bg-zinc-900 p-1 border border-zinc-800",
        class
    );
    rsx! {
        div { class: "{merged}", {children} }
    }
}

#[component]
pub fn TabsTrigger(
    active: bool,
    #[props(default)] class: String,
    onclick: EventHandler<MouseEvent>,
    children: Element,
) -> Element {
    let base = "inline-flex items-center justify-center whitespace-nowrap rounded-md px-3 py-1.5 text-xs font-medium transition-all cursor-pointer";
    let state = if active {
        "bg-zinc-800 text-zinc-50 shadow-sm"
    } else {
        "text-zinc-400 hover:text-zinc-200 hover:bg-zinc-800/50"
    };
    let merged = tw_merge!(base, state, class);
    rsx! {
        button {
            r#type: "button",
            class: "{merged}",
            onclick: move |evt| onclick.call(evt),
            {children}
        }
    }
}
