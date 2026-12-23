use dioxus::prelude::*;
use tw_merge::tw_merge;

#[component]
pub fn Input(
    #[props(default)] value: String,
    #[props(default)] placeholder: String,
    #[props(default = "text".to_string())] r#type: String,
    #[props(default)] class: String,
    #[props(default)] disabled: bool,
    oninput: Option<EventHandler<String>>,
) -> Element {
    let merged = tw_merge!(
        "flex h-9 w-full rounded-md border border-zinc-700 bg-zinc-950 px-3 py-1 text-sm text-zinc-100 shadow-sm transition-colors placeholder:text-zinc-500 focus-visible:outline-none focus-visible:ring-1 focus-visible:ring-orange-500 disabled:cursor-not-allowed disabled:opacity-50",
        class
    );

    rsx! {
        input {
            r#type,
            class: "{merged}",
            value,
            placeholder,
            disabled,
            oninput: move |evt| {
                if let Some(cb) = &oninput {
                    cb.call(evt.value());
                }
            },
        }
    }
}

#[component]
pub fn Label(#[props(default)] class: String, children: Element) -> Element {
    let merged = tw_merge!("text-xs font-medium text-zinc-300 leading-none", class);
    rsx! {
        label { class: "{merged}", {children} }
    }
}

#[component]
pub fn Textarea(
    #[props(default)] value: String,
    #[props(default)] placeholder: String,
    #[props(default)] rows: i64,
    #[props(default)] class: String,
    oninput: Option<EventHandler<String>>,
) -> Element {
    let merged = tw_merge!(
        "flex w-full rounded-md border border-zinc-700 bg-zinc-950 px-3 py-2 text-sm text-zinc-100 shadow-sm placeholder:text-zinc-500 focus-visible:outline-none focus-visible:ring-1 focus-visible:ring-orange-500",
        class
    );
    rsx! {
        textarea {
            class: "{merged}",
            rows: if rows > 0 { rows } else { 3 },
            value,
            placeholder,
            oninput: move |evt| {
                if let Some(cb) = &oninput {
                    cb.call(evt.value());
                }
            },
        }
    }
}
