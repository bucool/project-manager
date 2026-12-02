use super::*;

#[derive(Clone, Serialize, Deserialize)]
pub(super) struct TextFolder {
    id: String,
    name: String,
}

pub(super) enum TextChange {
    CreateFolder(String),
    Save {
        id: Option<String>,
        title: String,
        body: String,
        folder: Option<String>,
    },
    Move {
        id: String,
        folder: Option<String>,
    },
}

impl TextChange {
    pub(super) fn apply(self, library: &mut Library) -> Result<()> {
        match self {
            Self::CreateFolder(name) => {
                let name = name.trim();
                ensure!(!name.is_empty(), "{}", tr("请输入文件夹名称"));
                ensure!(
                    !library.folders.iter().any(|f| f.name == name),
                    "{}",
                    tr("文件夹名称已存在")
                );
                library.folders.push(TextFolder {
                    id: unique(),
                    name: name.into(),
                });
            }
            Self::Save {
                id,
                title,
                body,
                folder,
            } => {
                let title = title.trim();
                ensure!(!title.is_empty(), "{}", tr("请输入标题"));
                if let Some(id) = id {
                    let entry = library.text_entry_mut(&id)?;
                    entry.title = title.into();
                    entry.body = body;
                } else {
                    library.check_folder(&folder)?;
                    library.entries.insert(
                        0,
                        Entry {
                            id: unique(),
                            kind: Kind::Text,
                            title: title.into(),
                            body,
                            folder,
                            target: String::new(),
                            bytes: 0,
                            thumbnail: false,
                        },
                    );
                }
            }
            Self::Move { id, folder } => {
                library.check_folder(&folder)?;
                library.text_entry_mut(&id)?.folder = folder;
            }
        }
        Ok(())
    }
}

impl Library {
    fn text_entry_mut(&mut self, id: &str) -> Result<&mut Entry> {
        self.entries
            .iter_mut()
            .find(|e| e.kind == Kind::Text && e.id == id)
            .context(tr("找不到文字卡片"))
    }

    fn check_folder(&self, id: &Option<String>) -> Result<()> {
        ensure!(
            id.as_ref()
                .is_none_or(|id| self.folders.iter().any(|f| &f.id == id)),
            "{}",
            tr("找不到文件夹")
        );
        Ok(())
    }
}

#[derive(Clone)]
struct DraggedText {
    id: String,
    title: String,
    colors: Colors,
}

impl Render for DraggedText {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .px_3()
            .py_2()
            .max_w(px(240.))
            .truncate()
            .rounded_md()
            .border_1()
            .border_color(rgb(self.colors.accent_border))
            .bg(rgb(self.colors.surface))
            .text_color(rgb(self.colors.ink))
            .child(self.title.clone())
    }
}

impl Inspiration {
    pub(super) fn open_text_form(
        &mut self,
        form: Dialog,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.busy || !self.loaded {
            return;
        }
        let entry = match &form {
            Dialog::Text(Some(id)) => self.library.entries.iter().find(|e| &e.id == id),
            _ => None,
        };
        let folder = matches!(form, Dialog::Folder);
        self.title.update(cx, |input, cx| {
            input.set_placeholder(tr(if folder { "文件夹名称" } else { "标题" }), window, cx);
            input.set_value(
                entry.map_or("", |e| e.title.as_str()).to_owned(),
                window,
                cx,
            );
            input.focus(window, cx);
        });
        if !folder {
            self.body.update(cx, |input, cx| {
                input.set_placeholder(tr("正文"), window, cx);
                input.set_value(entry.map_or("", |e| e.body.as_str()).to_owned(), window, cx);
            });
        }
        self.dialog = Some(form);
        self.dialog_error.clear();
        cx.notify();
    }

    pub(super) fn save_text_form(&mut self, form: Dialog, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        let title = self.title.read(cx).value().to_string();
        let change = match form {
            Dialog::Folder => TextChange::CreateFolder(title),
            Dialog::Text(id) => TextChange::Save {
                id,
                title,
                body: self.body.read(cx).value().to_string(),
                folder: self.folder.clone(),
            },
            _ => return,
        };
        self.send(Job::Text(change), "正在保存…", cx);
    }

    pub(super) fn folder_bar(&self, cx: &Context<Self>) -> AnyElement {
        div()
            .flex()
            .items_start()
            .gap_2()
            .flex_shrink_0()
            .child(self.folder_target(None, tr("未归档"), cx))
            .child(
                div()
                    .id("idea-folders")
                    .flex_1()
                    .min_w_0()
                    .max_h(px(112.))
                    .overflow_y_scroll()
                    .flex()
                    .flex_wrap()
                    .gap_2()
                    .children(
                        self.library
                            .folders
                            .iter()
                            .map(|f| self.folder_target(Some(&f.id), &f.name, cx)),
                    ),
            )
            .child(
                Button::new("add-text-folder")
                    .ghost()
                    .icon(IconName::Plus)
                    .label(tr("新建文件夹"))
                    .disabled(self.busy || !self.loaded)
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.open_text_form(Dialog::Folder, window, cx)
                    })),
            )
            .into_any_element()
    }

    fn folder_target(&self, id: Option<&String>, name: &str, cx: &Context<Self>) -> AnyElement {
        let colors = self.colors;
        let active = self.folder.as_ref() == id;
        let destination = id.cloned();
        let navigate = destination.clone();
        div()
            .id(SharedString::from(format!(
                "text-folder-{}",
                id.map_or("root", String::as_str)
            )))
            .flex()
            .items_center()
            .flex_shrink_0()
            .gap_2()
            .px_3()
            .h(px(34.))
            .rounded_md()
            .border_1()
            .border_color(rgb(if active {
                colors.accent_border
            } else {
                colors.line
            }))
            .bg(rgb(if active {
                colors.selected
            } else {
                colors.surface
            }))
            .cursor_pointer()
            .child(
                Icon::new(if id.is_some() {
                    IconName::Folder
                } else {
                    IconName::Inbox
                })
                .size(px(15.)),
            )
            .child(div().max_w(px(180.)).truncate().child(name.to_owned()))
            .drag_over::<DraggedText>(move |s, _, _, _| {
                s.bg(rgb(colors.selected)).border_color(rgb(colors.accent))
            })
            .on_drop(cx.listener(move |this, drag: &DraggedText, _, cx| {
                if this.busy || !this.loaded || this.folder == destination {
                    return;
                }
                this.send(
                    Job::Text(TextChange::Move {
                        id: drag.id.clone(),
                        folder: destination.clone(),
                    }),
                    "正在保存…",
                    cx,
                );
            }))
            .on_click(cx.listener(move |this, _, _, cx| {
                this.folder = navigate.clone();
                this.smooth.cancel();
                cx.notify();
            }))
            .into_any_element()
    }

    pub(super) fn text_card(&self, entry: &Entry, width: f32, cx: &Context<Self>) -> AnyElement {
        let colors = self.colors;
        let edit = entry.id.clone();
        let remove = edit.clone();
        let drag = DraggedText {
            id: edit.clone(),
            title: entry.title.clone(),
            colors,
        };
        let mut chars = entry.body.trim().chars();
        let mut excerpt: String = chars.by_ref().take(180).collect();
        if chars.next().is_some() {
            excerpt.push('…');
        }
        div()
            .id(SharedString::from(format!("text-card-{edit}")))
            .w(px(width))
            .h(px(144.))
            .p_3()
            .flex()
            .flex_col()
            .gap_2()
            .overflow_hidden()
            .rounded_md()
            .border_1()
            .border_color(rgb(colors.line))
            .bg(rgb(colors.surface))
            .cursor_pointer()
            .hover(move |s| s.border_color(rgb(colors.accent_border)))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(entry.title.clone()),
                    )
                    .child(
                        Button::new(SharedString::from(format!("remove-text-{edit}")))
                            .ghost()
                            .icon(crate::assets::ActionIcon::Trash)
                            .tooltip(tr("移除记录"))
                            .size(px(28.))
                            .disabled(self.busy)
                            .on_click(cx.listener(move |this, _, window, cx| {
                                cx.stop_propagation();
                                this.dialog = Some(Dialog::Remove(remove.clone()));
                                this.focus.focus(window);
                                cx.notify();
                            })),
                    ),
            )
            .child(
                div()
                    .min_h_0()
                    .overflow_hidden()
                    .text_size(px(13.))
                    .text_color(rgb(colors.muted))
                    .line_clamp(3)
                    .child(excerpt),
            )
            .on_drag(drag, |drag, _, _, cx| cx.new(|_| drag.clone()))
            .on_click(cx.listener(move |this, _, window, cx| {
                this.open_text_form(Dialog::Text(Some(edit.clone())), window, cx)
            }))
            .into_any_element()
    }
}
