#!/usr/bin/env python3
"""Génère src/bindings_ext.rs : interfaces WinRT écrites à la main, au même
format minimal que src/bindings.rs (windows-bindgen 0.103).

Les IID et l'ordre des tables virtuelles viennent des métadonnées publiées
(Microsoft.WindowsAppSDK / Windows SDK, reprises de la projection
naui-winui3 et du crate windows 0.62). Seules les méthodes utilisées sont
typées ; les autres emplacements de la table restent des `usize`.

    python3 tools/handbind/gen.py > crates/nativeui-backend-winui/src/bindings_ext.rs
"""

C = "*mut core::ffi::c_void"

# (interface, iid, champs de la table dans l'ordre, {méthode: (args, retour)})
# Types : f64, bool, i32, str (HSTRING), "obj:Type" (interface ou classe).
IFACES = [
    ("ISlider", "0xf7418ecf_7c35_5216_8bf1_d82d47cce5df",
     "IntermediateValue SetIntermediateValue StepFrequency SetStepFrequency SnapsTo SetSnapsTo TickFrequency SetTickFrequency TickPlacement SetTickPlacement Orientation SetOrientation IsDirectionReversed SetIsDirectionReversed IsThumbToolTipEnabled SetIsThumbToolTipEnabled ThumbToolTipValueConverter SetThumbToolTipValueConverter Header SetHeader HeaderTemplate SetHeaderTemplate",
     {"SetStepFrequency": (["f64"], None), "SetIsThumbToolTipEnabled": (["bool"], None)}),
    ("INumberBox", "0xc18eb0e9_29fb_525d_abbc_d6b2110f542e",
     "Minimum SetMinimum Maximum SetMaximum Value SetValue SmallChange SetSmallChange LargeChange SetLargeChange Text SetText Header SetHeader HeaderTemplate SetHeaderTemplate PlaceholderText SetPlaceholderText SelectionFlyout SetSelectionFlyout SelectionHighlightColor SetSelectionHighlightColor TextReadingOrder SetTextReadingOrder PreventKeyboardDisplayOnProgrammaticFocus SetPreventKeyboardDisplayOnProgrammaticFocus Description SetDescription ValidationMode SetValidationMode SpinButtonPlacementMode SetSpinButtonPlacementMode IsWrapEnabled SetIsWrapEnabled AcceptsExpression SetAcceptsExpression NumberFormatter SetNumberFormatter ValueChanged RemoveValueChanged",
     {"SetMinimum": (["f64"], None), "SetMaximum": (["f64"], None), "Value": ([], "f64"),
      "SetValue": (["f64"], None), "SetSmallChange": (["f64"], None), "SetLargeChange": (["f64"], None),
      "SetPlaceholderText": (["str"], None), "SetSpinButtonPlacementMode": (["i32"], None)}),
    ("INumberBoxStatics", "0x251ec05c_a77c_5540_be39_6053f797cde7",
     "MinimumProperty MaximumProperty ValueProperty SmallChangeProperty LargeChangeProperty TextProperty HeaderProperty HeaderTemplateProperty PlaceholderTextProperty SelectionFlyoutProperty SelectionHighlightColorProperty TextReadingOrderProperty PreventKeyboardDisplayOnProgrammaticFocusProperty DescriptionProperty ValidationModeProperty SpinButtonPlacementModeProperty IsWrapEnabledProperty AcceptsExpressionProperty NumberFormatterProperty",
     {"ValueProperty": ([], "obj:DependencyProperty")}),
    ("IToggleButton", "0x686fbaa4_c866_568b_8f75_481d8d545291",
     "IsChecked SetIsChecked IsThreeState SetIsThreeState Checked RemoveChecked Unchecked RemoveUnchecked Indeterminate RemoveIndeterminate",
     {"IsChecked": ([], "obj:windows_reference::IReference<bool>"),
      "SetIsChecked": (["obj:windows_reference::IReference<bool>"], None)}),
    ("ICalendarDatePicker", "0xe3d9faa1_0fd0_5932_a6db_ff00c003ac21",
     "Date SetDate IsCalendarOpen SetIsCalendarOpen DateFormat SetDateFormat PlaceholderText SetPlaceholderText Header SetHeader HeaderTemplate SetHeaderTemplate CalendarViewStyle SetCalendarViewStyle LightDismissOverlayMode SetLightDismissOverlayMode Description SetDescription MinDate SetMinDate MaxDate SetMaxDate IsTodayHighlighted SetIsTodayHighlighted DisplayMode SetDisplayMode FirstDayOfWeek SetFirstDayOfWeek DayOfWeekFormat SetDayOfWeekFormat CalendarIdentifier SetCalendarIdentifier IsOutOfScopeEnabled SetIsOutOfScopeEnabled IsGroupLabelVisible SetIsGroupLabelVisible CalendarViewDayItemChanging RemoveCalendarViewDayItemChanging DateChanged RemoveDateChanged Opened RemoveOpened Closed RemoveClosed SetDisplayDate SetYearDecadeDisplayDimensions",
     {"Date": ([], "obj:windows_reference::IReference<windows_time::DateTime>"),
      "SetDate": (["obj:windows_reference::IReference<windows_time::DateTime>"], None),
      "SetPlaceholderText": (["str"], None)}),
    ("ICalendarDatePickerStatics", "0xe74eb740_1aeb_591f_b84a_ef881c3b527e",
     "DateProperty IsCalendarOpenProperty DateFormatProperty PlaceholderTextProperty HeaderProperty HeaderTemplateProperty CalendarViewStyleProperty LightDismissOverlayModeProperty DescriptionProperty MinDateProperty MaxDateProperty IsTodayHighlightedProperty DisplayModeProperty FirstDayOfWeekProperty DayOfWeekFormatProperty CalendarIdentifierProperty IsOutOfScopeEnabledProperty IsGroupLabelVisibleProperty",
     {"DateProperty": ([], "obj:DependencyProperty")}),
    ("IExpander", "0xca633942_e584_55c2_b7ee_cffc73c8127a",
     "Header SetHeader HeaderTemplate SetHeaderTemplate HeaderTemplateSelector SetHeaderTemplateSelector IsExpanded SetIsExpanded ExpandDirection SetExpandDirection Expanding RemoveExpanding Collapsed RemoveCollapsed TemplateSettings",
     {"SetHeader": (["obj:windows_core::IInspectable"], None), "IsExpanded": ([], "bool"),
      "SetIsExpanded": (["bool"], None)}),
    ("IExpanderStatics", "0xb742c27b_c023_5096_8c2a_717d324afb7e",
     "HeaderProperty HeaderTemplateProperty HeaderTemplateSelectorProperty IsExpandedProperty ExpandDirectionProperty",
     {"IsExpandedProperty": ([], "obj:DependencyProperty")}),
    ("IInfoBar", "0xc1c3a438_dd79_5d22_9e42_5a3cdf8113a9",
     "IsOpen SetIsOpen Title SetTitle Message SetMessage Severity SetSeverity IconSource SetIconSource IsIconVisible SetIsIconVisible IsClosable SetIsClosable CloseButtonStyle SetCloseButtonStyle CloseButtonCommand SetCloseButtonCommand CloseButtonCommandParameter SetCloseButtonCommandParameter ActionButton SetActionButton Content SetContent ContentTemplate SetContentTemplate TemplateSettings CloseButtonClick RemoveCloseButtonClick Closing RemoveClosing Closed RemoveClosed",
     {"IsOpen": ([], "bool"), "SetIsOpen": (["bool"], None), "SetTitle": (["str"], None),
      "SetMessage": (["str"], None), "SetSeverity": (["i32"], None), "SetIsClosable": (["bool"], None),
      "SetActionButton": (["obj:ButtonBase"], None)}),
    ("IInfoBarStatics", "0x5fb1e80d_ea5d_57ba_9915_b6782b982aca",
     "IsOpenProperty TitleProperty MessageProperty SeverityProperty IconSourceProperty IsIconVisibleProperty IsClosableProperty CloseButtonStyleProperty CloseButtonCommandProperty CloseButtonCommandParameterProperty ActionButtonProperty ContentProperty ContentTemplateProperty TemplateSettingsProperty",
     {"IsOpenProperty": ([], "obj:DependencyProperty")}),
    ("IFlyout", "0xd4a1eb7d_59b8_5df9_87c3_bd5e3856923f",
     "Content SetContent FlyoutPresenterStyle SetFlyoutPresenterStyle",
     {"SetContent": (["obj:UIElement"], None)}),
    # Même IID que IContentDialogClosingEventArgs (vide dans bindings.rs).
    ("IContentDialogClosingEventArgsExt", "0x12782103_3b80_511c_9128_12cb8cdac444",
     "Result Cancel SetCancel GetDeferral",
     {"Result": ([], "i32"), "SetCancel": (["bool"], None)}),
    # Même IID que IPropertyValueStatics (seul CreateString y est typé).
    ("IPropertyValueStaticsExt", "0x629bdbc8_d932_4ff4_96b9_8d96c5c1e858",
     "CreateEmpty CreateUInt8 CreateInt16 CreateUInt16 CreateInt32 CreateUInt32 CreateInt64 CreateUInt64 CreateSingle CreateDouble CreateChar16 CreateBoolean CreateString CreateInspectable CreateGuid CreateDateTime CreateTimeSpan CreatePoint",
     {"CreateDouble": (["f64"], "obj:windows_core::IInspectable"), "CreateBoolean": (["bool"], "obj:windows_core::IInspectable")}),
    # Windows.UI.Notifications / Windows.Data.Xml.Dom (Windows SDK).
    ("IToastNotificationManagerStatics", "0x50ac103f_d235_4598_bbef_98fe4d1a3ad4",
     "CreateToastNotifier CreateToastNotifierWithId GetTemplateContent",
     {"CreateToastNotifierWithId": (["str"], "obj:IToastNotifier")}),
    ("IToastNotifier", "0x75927b93_03f3_41ec_91d3_6e5bac1b38e7",
     "Show Hide Setting AddToSchedule RemoveFromSchedule GetScheduledToastNotifications",
     {"Show": (["obj:windows_core::IInspectable"], None)}),
    ("IToastNotificationFactory", "0x04124b20_82c6_4229_b109_fd9ed4662b53",
     "CreateToastNotification",
     {"CreateToastNotification": (["obj:windows_core::IInspectable"], "obj:windows_core::IInspectable")}),
    ("IXmlDocumentIO", "0x6cd0e74e_ee65_4489_9ebf_ca43e87ba637",
     "LoadXml LoadXmlWithSettings SaveToFileAsync",
     {"LoadXml": (["str"], None)}),
]

# Classes dont on utilise les fabriques (statiques, activation).
CLASSES = [
    ("NumberBoxClass", "Microsoft.UI.Xaml.Controls.NumberBox"),
    ("CalendarDatePickerClass", "Microsoft.UI.Xaml.Controls.CalendarDatePicker"),
    ("ExpanderClass", "Microsoft.UI.Xaml.Controls.Expander"),
    ("InfoBarClass", "Microsoft.UI.Xaml.Controls.InfoBar"),
    ("ToastNotificationManagerClass", "Windows.UI.Notifications.ToastNotificationManager"),
    ("ToastNotificationClass", "Windows.UI.Notifications.ToastNotification"),
    ("XmlDocumentClass", "Windows.Data.Xml.Dom.XmlDocument"),
]

def abi(t):
    return {"f64": "f64", "bool": "bool", "i32": "i32"}.get(t, C)

def out():
    p = print
    p("// Interfaces WinRT écrites à la main : voir tools/handbind/gen.py.")
    p("// Ne pas modifier à la main, relancer le script.")
    p("#![allow(non_snake_case, non_camel_case_types, dead_code, clippy::all, clippy::undocumented_unsafe_blocks)]")
    p("use crate::bindings::*;\n")
    for name, iid, fields, methods in IFACES:
        fields = fields.split()
        for m in methods:
            assert m in fields, (name, m)
        p(f"windows_core::imp::define_winrt_interface!(\n    {name},\n    {name}_Vtbl,\n    {iid}\n);")
        p(f"impl {name} {{")
        for m in fields:
            if m not in methods:
                continue
            args, ret = methods[m]
            gens, params, call = [], [], []
            for i, a in enumerate(args):
                if a.startswith("obj:"):
                    gens.append(f"P{i}: windows_core::Param<{a[4:]}>")
                    params.append(f"a{i}: P{i}")
                    call.append(f"a{i}.param().abi()")
                elif a == "str":
                    params.append(f"a{i}: &str")
                    call.append(f"core::mem::transmute_copy(&windows_core::HSTRING::from(a{i}))")
                else:
                    params.append(f"a{i}: {a}")
                    call.append(f"a{i}")
            g = f"<{', '.join(f'P{i}' for i in range(len(gens)))}>" if gens else ""
            w = f"\n    where\n        {', '.join(gens)}," if gens else ""
            rty = "()" if ret is None else (ret[4:] if ret.startswith("obj:") else ret)
            p(f"    pub fn {m}{g}(&self{''.join(', ' + x for x in params)}) -> windows_core::Result<{rty}>{w}\n    {{")
            p("        unsafe {")
            if ret is not None:
                p("            let mut result__ = core::mem::zeroed();")
            cargs = ["windows_core::Interface::as_raw(self)"] + call + (["&mut result__"] if ret else [])
            p(f"            (windows_core::Interface::vtable(self).{m})(")
            for a in cargs:
                p(f"                {a},")
            if ret is None:
                p("            )\n            .ok()")
            elif ret.startswith("obj:"):
                p("            )\n            .and_then(|| windows_core::imp::from_abi(result__))")
            else:
                p("            )\n            .map(|| result__)")
            p("        }\n    }")
        p("}")
        p(f"#[repr(C)]\npub struct {name}_Vtbl {{\n    pub base__: windows_core::IInspectable_Vtbl,")
        for m in fields:
            if m in methods:
                args, ret = methods[m]
                sig = [C] + [abi(a) for a in args] + ([f"*mut {abi(ret)}" if not ret.startswith('obj:') else f"*mut {C}"] if ret else [])
                p(f"    pub {m}: unsafe extern \"system\" fn({', '.join(sig)}) -> windows_core::HRESULT,")
            else:
                p(f"    {m}: usize,")
        p("}")
    for cls, rn in CLASSES:
        p(f"pub struct {cls};\nimpl windows_core::RuntimeName for {cls} {{\n    const NAME: &'static str = \"{rn}\";\n}}")
    p("""
/// Statiques d'une classe (fabrique d'activation mise en cache par Windows).
pub fn statics<C: windows_core::RuntimeName, I: windows_core::Interface>() -> windows_core::Result<I> {
    windows_core::factory::<C, I>()
}

/// Instance d'une classe activable sans argument, vue par l'interface `I`.
pub fn activate<C: windows_core::RuntimeName, I: windows_core::Interface>() -> windows_core::Result<I> {
    windows_core::factory::<C, windows_core::imp::IGenericFactory>()?.ActivateInstance::<I>()
}""")

out()
