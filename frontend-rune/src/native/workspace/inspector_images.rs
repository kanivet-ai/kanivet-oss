use super::*;

/// Shared control for both running Pod and template image references.
pub(super) fn inspect_image_button(key: String, image: &str, title: &str, p: P) -> El {
    area(key, title, p)
        .center()
        .gap(6.)
        .h(26.)
        .px(8.)
        .radius(6.)
        .fill(p.card)
        .help(format!("Open {image} in an Image tab"))
        .child(pic(&i::STORAGE, 13., p.sub))
        .child(label(title, 12., 500., p.fg))
}

pub(super) fn workload_images(s: &Workspace, kind: &str, p: P) -> Option<El> {
    let images = s.template_images(kind);
    if images.is_empty() {
        return None;
    }
    let mut out = col().w_full().child(
        section(s, "workload-images", "Images", &i::STORAGE, p).child(label(
            images.len().to_string(),
            11.,
            500.,
            p.dim,
        )),
    );
    if s.section_open("workload-images") {
        let mut group = group_for(p);
        for (index, image) in images.into_iter().enumerate() {
            if index > 0 {
                group = group.child(line(p))
            }
            let mut item = row().w_full().center_y().gap(6.).h(38.).px(12.).child(
                label(&image.container, 12.5, 500., p.fg)
                    .max_w(114.)
                    .help(image.container.clone()),
            );
            if image.init {
                item = item.child(
                    label("init", 10.5, 500., p.sub)
                        .px(5.)
                        .py(2.)
                        .radius(4.)
                        .fill(p.ctrl),
                );
            }
            item = item.child(
                mono(images::short_reference(&image.reference), 11.5, 400., p.sub)
                    .w(0.)
                    .grow(1.)
                    .help(image.reference.clone()),
            );
            let inspect = inspect_image_button(
                format!("inspect-template-{index}"),
                &image.reference,
                "Inspect",
                p,
            );
            group = group.child(item.child(
                inspect.on_press(move |s: &mut Workspace| s.inspect_template_image(&image)),
            ));
        }
        out = out.child(group);
    }
    Some(out.child(el().h(14.)).child(hline(p)))
}

#[cfg(test)]
#[path = "inspector_image_tests.rs"]
mod tests;
