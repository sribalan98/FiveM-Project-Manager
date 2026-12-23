use dioxus::prelude::*;
use tw_merge::tw_merge;

#[component]
pub fn Card(#[props(default)] class: String, children: Element) -> Element {
    let merged = tw_merge!(
        "rounded-xl border border-zinc-800 bg-zinc-900/70 text-zinc-100 shadow-sm",
        class
    );
    rsx! {
        div { class: "{merged}", {children} }
    }
}

#[component]
pub fn CardHeader(#[props(default)] class: String, children: Element) -> Element {
    let merged = tw_merge!("flex flex-col space-y-1.5 p-5", class);
    rsx! {
        div { class: "{merged}", {children} }
    }
}

#[component]
pub fn CardTitle(#[props(default)] class: String, children: Element) -> Element {
    let merged = tw_merge!("font-semibold leading-none tracking-tight text-zinc-50", class);
    rsx! {
        h3 { class: "{merged}", {children} }
    }
}

#[component]
pub fn CardDescription(#[props(default)] class: String, children: Element) -> Element {
    let merged = tw_merge!("text-xs text-zinc-400", class);
    rsx! {
        p { class: "{merged}", {children} }
    }
}

#[component]
pub fn CardContent(#[props(default)] class: String, children: Element) -> Element {
    let merged = tw_merge!("p-5 pt-0", class);
    rsx! {
        div { class: "{merged}", {children} }
    }
}

#[component]
pub fn CardFooter(#[props(default)] class: String, children: Element) -> Element {
    let merged = tw_merge!("flex items-center p-5 pt-0", class);
    rsx! {
        div { class: "{merged}", {children} }
    }
}
