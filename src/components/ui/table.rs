use dioxus::prelude::*;
use tw_merge::tw_merge;

#[component]
pub fn Table(#[props(default)] class: String, children: Element) -> Element {
    let merged = tw_merge!("w-full caption-bottom text-sm", class);
    rsx! {
        div { class: "w-full overflow-auto rounded-lg border border-zinc-800",
            table { class: "{merged}", {children} }
        }
    }
}

#[component]
pub fn TableHeader(children: Element) -> Element {
    rsx! {
        thead { class: "bg-zinc-900/80 border-b border-zinc-800", {children} }
    }
}

#[component]
pub fn TableBody(children: Element) -> Element {
    rsx! {
        tbody { class: "divide-y divide-zinc-800/80", {children} }
    }
}

#[component]
pub fn TableRow(#[props(default)] class: String, children: Element) -> Element {
    let merged = tw_merge!("transition-colors hover:bg-zinc-900/60", class);
    rsx! {
        tr { class: "{merged}", {children} }
    }
}

#[component]
pub fn TableHead(#[props(default)] class: String, children: Element) -> Element {
    let merged = tw_merge!(
        "h-9 px-3 text-left align-middle text-[11px] font-medium uppercase tracking-wider text-zinc-400",
        class
    );
    rsx! {
        th { class: "{merged}", {children} }
    }
}

#[component]
pub fn TableCell(#[props(default)] class: String, children: Element) -> Element {
    let merged = tw_merge!("px-3 py-2.5 align-middle text-xs text-zinc-200", class);
    rsx! {
        td { class: "{merged}", {children} }
    }
}
