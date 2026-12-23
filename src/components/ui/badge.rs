use dioxus::prelude::*;
use tw_merge::tw_merge;

#[derive(Clone, Copy, PartialEq, Default)]
pub enum BadgeVariant {
    #[default]
    Default,
    Secondary,
    Outline,
    Success,
    Warning,
    Destructive,
    Info,
}

#[component]
pub fn Badge(
    #[props(default)] variant: BadgeVariant,
    #[props(default)] class: String,
    children: Element,
) -> Element {
    let base = "inline-flex items-center gap-1 rounded-md border px-2 py-0.5 text-[11px] font-medium transition-colors whitespace-nowrap";
    let variant_cls = match variant {
        BadgeVariant::Default => "border-transparent bg-orange-500/20 text-orange-300",
        BadgeVariant::Secondary => "border-transparent bg-zinc-800 text-zinc-200",
        BadgeVariant::Outline => "border-zinc-700 text-zinc-300",
        BadgeVariant::Success => "border-emerald-500/30 bg-emerald-500/15 text-emerald-300",
        BadgeVariant::Warning => "border-amber-500/30 bg-amber-500/15 text-amber-300",
        BadgeVariant::Destructive => "border-red-500/30 bg-red-500/15 text-red-300",
        BadgeVariant::Info => "border-sky-500/30 bg-sky-500/15 text-sky-300",
    };
    let merged = tw_merge!(base, variant_cls, class);
    rsx! {
        span { class: "{merged}", {children} }
    }
}
