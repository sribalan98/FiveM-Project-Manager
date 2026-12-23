use dioxus::prelude::*;
use tw_merge::tw_merge;

#[derive(Clone, Copy, PartialEq, Default)]
pub enum ButtonVariant {
    #[default]
    Default,
    Secondary,
    Outline,
    Ghost,
    Destructive,
}

#[allow(dead_code)]
#[derive(Clone, Copy, PartialEq, Default)]
pub enum ButtonSize {
    #[default]
    Default,
    Sm,
    Lg,
    Icon,
}

#[component]
pub fn Button(
    #[props(default)] variant: ButtonVariant,
    #[props(default)] size: ButtonSize,
    #[props(default)] class: String,
    #[props(default)] disabled: bool,
    #[props(default = "button".to_string())] r#type: String,
    #[props(default)] title: Option<String>,
    onclick: Option<EventHandler<MouseEvent>>,
    children: Element,
) -> Element {
    let base = "inline-flex items-center justify-center gap-2 whitespace-nowrap rounded-md text-sm font-medium transition-colors focus-visible:outline-none focus-visible:ring-1 focus-visible:ring-orange-500 disabled:pointer-events-none disabled:opacity-50 cursor-pointer";
    let variant_cls = match variant {
        ButtonVariant::Default => "bg-orange-500 text-zinc-950 hover:bg-orange-400 shadow-sm",
        ButtonVariant::Secondary => "bg-zinc-800 text-zinc-100 hover:bg-zinc-700",
        ButtonVariant::Outline => {
            "border border-zinc-700 bg-transparent text-zinc-200 hover:bg-zinc-800 hover:text-zinc-50"
        }
        ButtonVariant::Ghost => "bg-transparent text-zinc-300 hover:bg-zinc-800 hover:text-zinc-50",
        ButtonVariant::Destructive => "bg-red-600/90 text-white hover:bg-red-500 shadow-sm",
    };
    let size_cls = match size {
        ButtonSize::Default => "h-9 px-4 py-2",
        ButtonSize::Sm => "h-8 rounded-md px-3 text-xs",
        ButtonSize::Lg => "h-10 rounded-md px-6 text-sm",
        ButtonSize::Icon => "h-8 w-8 p-0",
    };
    let merged = tw_merge!(base, variant_cls, size_cls, class);

    rsx! {
        button {
            r#type,
            class: "{merged}",
            disabled,
            title: title.unwrap_or_default(),
            onclick: move |evt| {
                if let Some(cb) = &onclick {
                    cb.call(evt);
                }
            },
            {children}
        }
    }
}
