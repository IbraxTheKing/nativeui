//! Listes, listes déroulantes, sélection et images.

use super::*;

pub(crate) fn set_items(e: &Entry, items: &[String]) -> Result<()> {
    match e.kind {
        WidgetKind::ComboBox => {
            let v = xaml::items(&e.element)?;
            v.Clear()?;
            for s in items {
                v.Append(&xaml::boxed(s)?)?;
            }
        }
        WidgetKind::Segmented => {
            let v: IVector<SelectorBarItem> = e.element.cast::<ISelectorBar>()?.Items()?.cast()?;
            v.Clear()?;
            for s in items {
                let it = SelectorBarItem::new()?;
                it.cast::<ISelectorBarItem>()?.SetText(s)?;
                v.Append(&it)?;
            }
        }
        _ => {}
    }
    Ok(())
}

pub(crate) fn set_list_items(el: &UIElement, items: &[ListItem]) -> Result<()> {
    let Ok(sel) = el.cast::<ISelector>() else {
        return Ok(());
    };
    let selected = sel.SelectedIndex()?;
    let v = xaml::items(el)?;
    v.Clear()?;
    for (n, it) in items.iter().enumerate() {
        v.Append(&list_row(n, it)?.cast::<IInspectable>()?)?;
    }
    if selected >= 0 && (selected as usize) < items.len() {
        sel.SetSelectedIndex(selected)?;
    }
    Ok(())
}

/// `Prop::ListItemsSplice` : seules les lignes retirées ou insérées sont
/// recréées ; les suivantes sont seulement renommées (« nuirow-N » porte
/// l'indice). L'index sélectionné est conservé.
pub(crate) fn splice_list_items(el: &UIElement, index: usize, remove: usize, insert: &[ListItem]) -> Result<()> {
    let Ok(sel) = el.cast::<ISelector>() else {
        return Ok(());
    };
    let selected = sel.SelectedIndex()?;
    let v = xaml::items(el)?;
    let index = (index as u32).min(v.Size()?);
    for _ in 0..remove {
        if index >= v.Size()? {
            break;
        }
        v.RemoveAt(index)?;
    }
    for (k, it) in insert.iter().enumerate() {
        let n = index as usize + k;
        v.InsertAt(n as u32, &list_row(n, it)?.cast::<IInspectable>()?)?;
    }
    if remove != insert.len() {
        for n in index + insert.len() as u32..v.Size()? {
            if let Ok(fe) = v.GetAt(n)?.cast::<IFrameworkElement>() {
                fe.SetName(&format!("nuirow-{n}"))?;
            }
        }
    }
    let len = v.Size()? as i32;
    let want = if selected >= 0 && selected < len { selected } else { -1 };
    if sel.SelectedIndex()? != want {
        sel.SetSelectedIndex(want)?;
    }
    Ok(())
}

pub(crate) fn list_row(n: usize, it: &ListItem) -> Result<StackPanel> {
    let row = StackPanel::new()?;
    // Repère de ligne pour les menus contextuels (`system::row_of`).
    xaml::fe(&row)?.SetName(&format!("nuirow-{n}"))?;
    let sp = row.cast::<IStackPanel>()?;
    sp.SetOrientation(crate::bindings::Orientation::Horizontal)?;
    sp.SetSpacing(12.0)?;
    xaml::fe(&row)?.SetMargin(Thickness {
        left: it.indent as f64 * 16.0,
        top: 2.0,
        right: 0.0,
        bottom: 2.0,
    })?;
    if let Some(icon) = it.icon {
        let i = xaml::icon(crate::look::glyph(icon), 16.0)?;
        xaml::fe(&i)?.SetVerticalAlignment(VerticalAlignment::Center)?;
        if let Some(c) = it.tint {
            i.cast::<crate::bindings::IIconElement>()?.SetForeground(&xaml::solid(c)?)?;
        }
        xaml::append(&row, &i)?;
    }
    let col = StackPanel::new()?;
    let t = xaml::text_block(&it.title)?;
    xaml::set_style(&t, Some(&style::text_key(TextStyle::Body, Tone::Neutral)))?;
    xaml::append(&col, &t)?;
    if let Some(s) = &it.subtitle {
        let st = xaml::text_block(s)?;
        xaml::set_style(&st, Some(&style::text_key(TextStyle::Caption, Tone::Dim)))?;
        xaml::append(&col, &st)?;
    }
    xaml::append(&row, &col)?;
    // Une ligne composée n'a pas de nom d'elle-même pour le Narrateur.
    let name = it.subtitle.as_ref().map_or_else(|| it.title.clone(), |s| format!("{}, {s}", it.title));
    AutomationProperties::SetName(&row.cast::<UIElement>()?, &name)?;
    Ok(row)
}

pub(crate) fn set_selected(kind: WidgetKind, el: &UIElement, index: Option<usize>) -> Result<()> {
    match kind {
        WidgetKind::ComboBox | WidgetKind::ItemList => {
            el.cast::<ISelector>()?
                .SetSelectedIndex(index.map(|i| i as i32).unwrap_or(-1))?;
        }
        WidgetKind::Segmented => {
            let bar = el.cast::<ISelectorBar>()?;
            let items: IVector<SelectorBarItem> = bar.Items()?.cast()?;
            match index.filter(|i| (*i as u32) < items.Size().unwrap_or(0)) {
                Some(i) => bar.SetSelectedItem(&items.GetAt(i as u32)?)?,
                None => bar.SetSelectedItem(None::<&SelectorBarItem>)?,
            }
        }
        _ => {}
    }
    Ok(())
}

pub(crate) fn set_image(el: &UIElement, img: Option<&ImageData>) -> Result<()> {
    let image = el.cast::<IImage>()?;
    let Some(img) = img else {
        return image.SetSource(None::<&ImageSource>);
    };
    // SoftwareBitmap attend du BGRA8 prémultiplié.
    let mut bgra = Vec::with_capacity(img.rgba.len());
    for p in img.rgba.chunks_exact(4) {
        let a = p[3] as u32;
        let pm = |c: u8| ((c as u32 * a + 127) / 255) as u8;
        bgra.extend_from_slice(&[pm(p[2]), pm(p[1]), pm(p[0]), p[3]]);
    }
    let buffer = CryptographicBuffer::CreateFromByteArray(&bgra)?;
    let bitmap = SoftwareBitmap::CreateCopyWithAlphaFromBuffer(
        &buffer,
        BitmapPixelFormat::Bgra8,
        img.width as i32,
        img.height as i32,
        BitmapAlphaMode::Premultiplied,
    )?;
    let source = SoftwareBitmapSource::new()?;
    // Opération asynchrone : l'image s'affiche dès qu'elle est prête.
    let _pending = source
        .cast::<ISoftwareBitmapSource>()?
        .SetBitmapAsync(&bitmap)?;
    image.SetSource(&source.cast::<ImageSource>()?)
}
