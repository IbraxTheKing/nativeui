// Interfaces WinRT écrites à la main : voir tools/handbind/gen.py.
// Ne pas modifier à la main, relancer le script.
#![allow(non_snake_case, non_camel_case_types, dead_code, clippy::all)]
use crate::bindings::*;

windows_core::imp::define_winrt_interface!(
    ISlider,
    ISlider_Vtbl,
    0xf7418ecf_7c35_5216_8bf1_d82d47cce5df
);
impl ISlider {
    pub fn SetStepFrequency(&self, a0: f64) -> windows_core::Result<()> {
        unsafe {
            (windows_core::Interface::vtable(self).SetStepFrequency)(
                windows_core::Interface::as_raw(self),
                a0,
            )
            .ok()
        }
    }
    pub fn SetIsThumbToolTipEnabled(&self, a0: bool) -> windows_core::Result<()> {
        unsafe {
            (windows_core::Interface::vtable(self).SetIsThumbToolTipEnabled)(
                windows_core::Interface::as_raw(self),
                a0,
            )
            .ok()
        }
    }
}
#[repr(C)]
pub struct ISlider_Vtbl {
    pub base__: windows_core::IInspectable_Vtbl,
    IntermediateValue: usize,
    SetIntermediateValue: usize,
    StepFrequency: usize,
    pub SetStepFrequency:
        unsafe extern "system" fn(*mut core::ffi::c_void, f64) -> windows_core::HRESULT,
    SnapsTo: usize,
    SetSnapsTo: usize,
    TickFrequency: usize,
    SetTickFrequency: usize,
    TickPlacement: usize,
    SetTickPlacement: usize,
    Orientation: usize,
    SetOrientation: usize,
    IsDirectionReversed: usize,
    SetIsDirectionReversed: usize,
    IsThumbToolTipEnabled: usize,
    pub SetIsThumbToolTipEnabled:
        unsafe extern "system" fn(*mut core::ffi::c_void, bool) -> windows_core::HRESULT,
    ThumbToolTipValueConverter: usize,
    SetThumbToolTipValueConverter: usize,
    Header: usize,
    SetHeader: usize,
    HeaderTemplate: usize,
    SetHeaderTemplate: usize,
}
windows_core::imp::define_winrt_interface!(
    INumberBox,
    INumberBox_Vtbl,
    0xc18eb0e9_29fb_525d_abbc_d6b2110f542e
);
impl INumberBox {
    pub fn SetMinimum(&self, a0: f64) -> windows_core::Result<()> {
        unsafe {
            (windows_core::Interface::vtable(self).SetMinimum)(
                windows_core::Interface::as_raw(self),
                a0,
            )
            .ok()
        }
    }
    pub fn SetMaximum(&self, a0: f64) -> windows_core::Result<()> {
        unsafe {
            (windows_core::Interface::vtable(self).SetMaximum)(
                windows_core::Interface::as_raw(self),
                a0,
            )
            .ok()
        }
    }
    pub fn Value(&self) -> windows_core::Result<f64> {
        unsafe {
            let mut result__ = core::mem::zeroed();
            (windows_core::Interface::vtable(self).Value)(
                windows_core::Interface::as_raw(self),
                &mut result__,
            )
            .map(|| result__)
        }
    }
    pub fn SetValue(&self, a0: f64) -> windows_core::Result<()> {
        unsafe {
            (windows_core::Interface::vtable(self).SetValue)(
                windows_core::Interface::as_raw(self),
                a0,
            )
            .ok()
        }
    }
    pub fn SetSmallChange(&self, a0: f64) -> windows_core::Result<()> {
        unsafe {
            (windows_core::Interface::vtable(self).SetSmallChange)(
                windows_core::Interface::as_raw(self),
                a0,
            )
            .ok()
        }
    }
    pub fn SetLargeChange(&self, a0: f64) -> windows_core::Result<()> {
        unsafe {
            (windows_core::Interface::vtable(self).SetLargeChange)(
                windows_core::Interface::as_raw(self),
                a0,
            )
            .ok()
        }
    }
    pub fn SetPlaceholderText(&self, a0: &str) -> windows_core::Result<()> {
        unsafe {
            (windows_core::Interface::vtable(self).SetPlaceholderText)(
                windows_core::Interface::as_raw(self),
                core::mem::transmute_copy(&windows_core::HSTRING::from(a0)),
            )
            .ok()
        }
    }
    pub fn SetSpinButtonPlacementMode(&self, a0: i32) -> windows_core::Result<()> {
        unsafe {
            (windows_core::Interface::vtable(self).SetSpinButtonPlacementMode)(
                windows_core::Interface::as_raw(self),
                a0,
            )
            .ok()
        }
    }
}
#[repr(C)]
pub struct INumberBox_Vtbl {
    pub base__: windows_core::IInspectable_Vtbl,
    Minimum: usize,
    pub SetMinimum: unsafe extern "system" fn(*mut core::ffi::c_void, f64) -> windows_core::HRESULT,
    Maximum: usize,
    pub SetMaximum: unsafe extern "system" fn(*mut core::ffi::c_void, f64) -> windows_core::HRESULT,
    pub Value: unsafe extern "system" fn(*mut core::ffi::c_void, *mut f64) -> windows_core::HRESULT,
    pub SetValue: unsafe extern "system" fn(*mut core::ffi::c_void, f64) -> windows_core::HRESULT,
    SmallChange: usize,
    pub SetSmallChange:
        unsafe extern "system" fn(*mut core::ffi::c_void, f64) -> windows_core::HRESULT,
    LargeChange: usize,
    pub SetLargeChange:
        unsafe extern "system" fn(*mut core::ffi::c_void, f64) -> windows_core::HRESULT,
    Text: usize,
    SetText: usize,
    Header: usize,
    SetHeader: usize,
    HeaderTemplate: usize,
    SetHeaderTemplate: usize,
    PlaceholderText: usize,
    pub SetPlaceholderText: unsafe extern "system" fn(
        *mut core::ffi::c_void,
        *mut core::ffi::c_void,
    ) -> windows_core::HRESULT,
    SelectionFlyout: usize,
    SetSelectionFlyout: usize,
    SelectionHighlightColor: usize,
    SetSelectionHighlightColor: usize,
    TextReadingOrder: usize,
    SetTextReadingOrder: usize,
    PreventKeyboardDisplayOnProgrammaticFocus: usize,
    SetPreventKeyboardDisplayOnProgrammaticFocus: usize,
    Description: usize,
    SetDescription: usize,
    ValidationMode: usize,
    SetValidationMode: usize,
    SpinButtonPlacementMode: usize,
    pub SetSpinButtonPlacementMode:
        unsafe extern "system" fn(*mut core::ffi::c_void, i32) -> windows_core::HRESULT,
    IsWrapEnabled: usize,
    SetIsWrapEnabled: usize,
    AcceptsExpression: usize,
    SetAcceptsExpression: usize,
    NumberFormatter: usize,
    SetNumberFormatter: usize,
    ValueChanged: usize,
    RemoveValueChanged: usize,
}
windows_core::imp::define_winrt_interface!(
    INumberBoxStatics,
    INumberBoxStatics_Vtbl,
    0x251ec05c_a77c_5540_be39_6053f797cde7
);
impl INumberBoxStatics {
    pub fn ValueProperty(&self) -> windows_core::Result<DependencyProperty> {
        unsafe {
            let mut result__ = core::mem::zeroed();
            (windows_core::Interface::vtable(self).ValueProperty)(
                windows_core::Interface::as_raw(self),
                &mut result__,
            )
            .and_then(|| windows_core::imp::from_abi(result__))
        }
    }
}
#[repr(C)]
pub struct INumberBoxStatics_Vtbl {
    pub base__: windows_core::IInspectable_Vtbl,
    MinimumProperty: usize,
    MaximumProperty: usize,
    pub ValueProperty: unsafe extern "system" fn(
        *mut core::ffi::c_void,
        *mut *mut core::ffi::c_void,
    ) -> windows_core::HRESULT,
    SmallChangeProperty: usize,
    LargeChangeProperty: usize,
    TextProperty: usize,
    HeaderProperty: usize,
    HeaderTemplateProperty: usize,
    PlaceholderTextProperty: usize,
    SelectionFlyoutProperty: usize,
    SelectionHighlightColorProperty: usize,
    TextReadingOrderProperty: usize,
    PreventKeyboardDisplayOnProgrammaticFocusProperty: usize,
    DescriptionProperty: usize,
    ValidationModeProperty: usize,
    SpinButtonPlacementModeProperty: usize,
    IsWrapEnabledProperty: usize,
    AcceptsExpressionProperty: usize,
    NumberFormatterProperty: usize,
}
windows_core::imp::define_winrt_interface!(
    IToggleButton,
    IToggleButton_Vtbl,
    0x686fbaa4_c866_568b_8f75_481d8d545291
);
impl IToggleButton {
    pub fn IsChecked(&self) -> windows_core::Result<windows_reference::IReference<bool>> {
        unsafe {
            let mut result__ = core::mem::zeroed();
            (windows_core::Interface::vtable(self).IsChecked)(
                windows_core::Interface::as_raw(self),
                &mut result__,
            )
            .and_then(|| windows_core::imp::from_abi(result__))
        }
    }
    pub fn SetIsChecked<P0>(&self, a0: P0) -> windows_core::Result<()>
    where
        P0: windows_core::Param<windows_reference::IReference<bool>>,
    {
        unsafe {
            (windows_core::Interface::vtable(self).SetIsChecked)(
                windows_core::Interface::as_raw(self),
                a0.param().abi(),
            )
            .ok()
        }
    }
}
#[repr(C)]
pub struct IToggleButton_Vtbl {
    pub base__: windows_core::IInspectable_Vtbl,
    pub IsChecked: unsafe extern "system" fn(
        *mut core::ffi::c_void,
        *mut *mut core::ffi::c_void,
    ) -> windows_core::HRESULT,
    pub SetIsChecked: unsafe extern "system" fn(
        *mut core::ffi::c_void,
        *mut core::ffi::c_void,
    ) -> windows_core::HRESULT,
    IsThreeState: usize,
    SetIsThreeState: usize,
    Checked: usize,
    RemoveChecked: usize,
    Unchecked: usize,
    RemoveUnchecked: usize,
    Indeterminate: usize,
    RemoveIndeterminate: usize,
}
windows_core::imp::define_winrt_interface!(
    ICalendarDatePicker,
    ICalendarDatePicker_Vtbl,
    0xe3d9faa1_0fd0_5932_a6db_ff00c003ac21
);
impl ICalendarDatePicker {
    pub fn Date(
        &self,
    ) -> windows_core::Result<windows_reference::IReference<windows_time::DateTime>> {
        unsafe {
            let mut result__ = core::mem::zeroed();
            (windows_core::Interface::vtable(self).Date)(
                windows_core::Interface::as_raw(self),
                &mut result__,
            )
            .and_then(|| windows_core::imp::from_abi(result__))
        }
    }
    pub fn SetDate<P0>(&self, a0: P0) -> windows_core::Result<()>
    where
        P0: windows_core::Param<windows_reference::IReference<windows_time::DateTime>>,
    {
        unsafe {
            (windows_core::Interface::vtable(self).SetDate)(
                windows_core::Interface::as_raw(self),
                a0.param().abi(),
            )
            .ok()
        }
    }
    pub fn SetPlaceholderText(&self, a0: &str) -> windows_core::Result<()> {
        unsafe {
            (windows_core::Interface::vtable(self).SetPlaceholderText)(
                windows_core::Interface::as_raw(self),
                core::mem::transmute_copy(&windows_core::HSTRING::from(a0)),
            )
            .ok()
        }
    }
}
#[repr(C)]
pub struct ICalendarDatePicker_Vtbl {
    pub base__: windows_core::IInspectable_Vtbl,
    pub Date: unsafe extern "system" fn(
        *mut core::ffi::c_void,
        *mut *mut core::ffi::c_void,
    ) -> windows_core::HRESULT,
    pub SetDate: unsafe extern "system" fn(
        *mut core::ffi::c_void,
        *mut core::ffi::c_void,
    ) -> windows_core::HRESULT,
    IsCalendarOpen: usize,
    SetIsCalendarOpen: usize,
    DateFormat: usize,
    SetDateFormat: usize,
    PlaceholderText: usize,
    pub SetPlaceholderText: unsafe extern "system" fn(
        *mut core::ffi::c_void,
        *mut core::ffi::c_void,
    ) -> windows_core::HRESULT,
    Header: usize,
    SetHeader: usize,
    HeaderTemplate: usize,
    SetHeaderTemplate: usize,
    CalendarViewStyle: usize,
    SetCalendarViewStyle: usize,
    LightDismissOverlayMode: usize,
    SetLightDismissOverlayMode: usize,
    Description: usize,
    SetDescription: usize,
    MinDate: usize,
    SetMinDate: usize,
    MaxDate: usize,
    SetMaxDate: usize,
    IsTodayHighlighted: usize,
    SetIsTodayHighlighted: usize,
    DisplayMode: usize,
    SetDisplayMode: usize,
    FirstDayOfWeek: usize,
    SetFirstDayOfWeek: usize,
    DayOfWeekFormat: usize,
    SetDayOfWeekFormat: usize,
    CalendarIdentifier: usize,
    SetCalendarIdentifier: usize,
    IsOutOfScopeEnabled: usize,
    SetIsOutOfScopeEnabled: usize,
    IsGroupLabelVisible: usize,
    SetIsGroupLabelVisible: usize,
    CalendarViewDayItemChanging: usize,
    RemoveCalendarViewDayItemChanging: usize,
    DateChanged: usize,
    RemoveDateChanged: usize,
    Opened: usize,
    RemoveOpened: usize,
    Closed: usize,
    RemoveClosed: usize,
    SetDisplayDate: usize,
    SetYearDecadeDisplayDimensions: usize,
}
windows_core::imp::define_winrt_interface!(
    ICalendarDatePickerStatics,
    ICalendarDatePickerStatics_Vtbl,
    0xe74eb740_1aeb_591f_b84a_ef881c3b527e
);
impl ICalendarDatePickerStatics {
    pub fn DateProperty(&self) -> windows_core::Result<DependencyProperty> {
        unsafe {
            let mut result__ = core::mem::zeroed();
            (windows_core::Interface::vtable(self).DateProperty)(
                windows_core::Interface::as_raw(self),
                &mut result__,
            )
            .and_then(|| windows_core::imp::from_abi(result__))
        }
    }
}
#[repr(C)]
pub struct ICalendarDatePickerStatics_Vtbl {
    pub base__: windows_core::IInspectable_Vtbl,
    pub DateProperty: unsafe extern "system" fn(
        *mut core::ffi::c_void,
        *mut *mut core::ffi::c_void,
    ) -> windows_core::HRESULT,
    IsCalendarOpenProperty: usize,
    DateFormatProperty: usize,
    PlaceholderTextProperty: usize,
    HeaderProperty: usize,
    HeaderTemplateProperty: usize,
    CalendarViewStyleProperty: usize,
    LightDismissOverlayModeProperty: usize,
    DescriptionProperty: usize,
    MinDateProperty: usize,
    MaxDateProperty: usize,
    IsTodayHighlightedProperty: usize,
    DisplayModeProperty: usize,
    FirstDayOfWeekProperty: usize,
    DayOfWeekFormatProperty: usize,
    CalendarIdentifierProperty: usize,
    IsOutOfScopeEnabledProperty: usize,
    IsGroupLabelVisibleProperty: usize,
}
windows_core::imp::define_winrt_interface!(
    IExpander,
    IExpander_Vtbl,
    0xca633942_e584_55c2_b7ee_cffc73c8127a
);
impl IExpander {
    pub fn SetHeader<P0>(&self, a0: P0) -> windows_core::Result<()>
    where
        P0: windows_core::Param<windows_core::IInspectable>,
    {
        unsafe {
            (windows_core::Interface::vtable(self).SetHeader)(
                windows_core::Interface::as_raw(self),
                a0.param().abi(),
            )
            .ok()
        }
    }
    pub fn IsExpanded(&self) -> windows_core::Result<bool> {
        unsafe {
            let mut result__ = core::mem::zeroed();
            (windows_core::Interface::vtable(self).IsExpanded)(
                windows_core::Interface::as_raw(self),
                &mut result__,
            )
            .map(|| result__)
        }
    }
    pub fn SetIsExpanded(&self, a0: bool) -> windows_core::Result<()> {
        unsafe {
            (windows_core::Interface::vtable(self).SetIsExpanded)(
                windows_core::Interface::as_raw(self),
                a0,
            )
            .ok()
        }
    }
}
#[repr(C)]
pub struct IExpander_Vtbl {
    pub base__: windows_core::IInspectable_Vtbl,
    Header: usize,
    pub SetHeader: unsafe extern "system" fn(
        *mut core::ffi::c_void,
        *mut core::ffi::c_void,
    ) -> windows_core::HRESULT,
    HeaderTemplate: usize,
    SetHeaderTemplate: usize,
    HeaderTemplateSelector: usize,
    SetHeaderTemplateSelector: usize,
    pub IsExpanded:
        unsafe extern "system" fn(*mut core::ffi::c_void, *mut bool) -> windows_core::HRESULT,
    pub SetIsExpanded:
        unsafe extern "system" fn(*mut core::ffi::c_void, bool) -> windows_core::HRESULT,
    ExpandDirection: usize,
    SetExpandDirection: usize,
    Expanding: usize,
    RemoveExpanding: usize,
    Collapsed: usize,
    RemoveCollapsed: usize,
    TemplateSettings: usize,
}
windows_core::imp::define_winrt_interface!(
    IExpanderStatics,
    IExpanderStatics_Vtbl,
    0xb742c27b_c023_5096_8c2a_717d324afb7e
);
impl IExpanderStatics {
    pub fn IsExpandedProperty(&self) -> windows_core::Result<DependencyProperty> {
        unsafe {
            let mut result__ = core::mem::zeroed();
            (windows_core::Interface::vtable(self).IsExpandedProperty)(
                windows_core::Interface::as_raw(self),
                &mut result__,
            )
            .and_then(|| windows_core::imp::from_abi(result__))
        }
    }
}
#[repr(C)]
pub struct IExpanderStatics_Vtbl {
    pub base__: windows_core::IInspectable_Vtbl,
    HeaderProperty: usize,
    HeaderTemplateProperty: usize,
    HeaderTemplateSelectorProperty: usize,
    pub IsExpandedProperty: unsafe extern "system" fn(
        *mut core::ffi::c_void,
        *mut *mut core::ffi::c_void,
    ) -> windows_core::HRESULT,
    ExpandDirectionProperty: usize,
}
windows_core::imp::define_winrt_interface!(
    IInfoBar,
    IInfoBar_Vtbl,
    0xc1c3a438_dd79_5d22_9e42_5a3cdf8113a9
);
impl IInfoBar {
    pub fn IsOpen(&self) -> windows_core::Result<bool> {
        unsafe {
            let mut result__ = core::mem::zeroed();
            (windows_core::Interface::vtable(self).IsOpen)(
                windows_core::Interface::as_raw(self),
                &mut result__,
            )
            .map(|| result__)
        }
    }
    pub fn SetIsOpen(&self, a0: bool) -> windows_core::Result<()> {
        unsafe {
            (windows_core::Interface::vtable(self).SetIsOpen)(
                windows_core::Interface::as_raw(self),
                a0,
            )
            .ok()
        }
    }
    pub fn SetTitle(&self, a0: &str) -> windows_core::Result<()> {
        unsafe {
            (windows_core::Interface::vtable(self).SetTitle)(
                windows_core::Interface::as_raw(self),
                core::mem::transmute_copy(&windows_core::HSTRING::from(a0)),
            )
            .ok()
        }
    }
    pub fn SetMessage(&self, a0: &str) -> windows_core::Result<()> {
        unsafe {
            (windows_core::Interface::vtable(self).SetMessage)(
                windows_core::Interface::as_raw(self),
                core::mem::transmute_copy(&windows_core::HSTRING::from(a0)),
            )
            .ok()
        }
    }
    pub fn SetSeverity(&self, a0: i32) -> windows_core::Result<()> {
        unsafe {
            (windows_core::Interface::vtable(self).SetSeverity)(
                windows_core::Interface::as_raw(self),
                a0,
            )
            .ok()
        }
    }
    pub fn SetIsClosable(&self, a0: bool) -> windows_core::Result<()> {
        unsafe {
            (windows_core::Interface::vtable(self).SetIsClosable)(
                windows_core::Interface::as_raw(self),
                a0,
            )
            .ok()
        }
    }
    pub fn SetActionButton<P0>(&self, a0: P0) -> windows_core::Result<()>
    where
        P0: windows_core::Param<ButtonBase>,
    {
        unsafe {
            (windows_core::Interface::vtable(self).SetActionButton)(
                windows_core::Interface::as_raw(self),
                a0.param().abi(),
            )
            .ok()
        }
    }
}
#[repr(C)]
pub struct IInfoBar_Vtbl {
    pub base__: windows_core::IInspectable_Vtbl,
    pub IsOpen:
        unsafe extern "system" fn(*mut core::ffi::c_void, *mut bool) -> windows_core::HRESULT,
    pub SetIsOpen: unsafe extern "system" fn(*mut core::ffi::c_void, bool) -> windows_core::HRESULT,
    Title: usize,
    pub SetTitle: unsafe extern "system" fn(
        *mut core::ffi::c_void,
        *mut core::ffi::c_void,
    ) -> windows_core::HRESULT,
    Message: usize,
    pub SetMessage: unsafe extern "system" fn(
        *mut core::ffi::c_void,
        *mut core::ffi::c_void,
    ) -> windows_core::HRESULT,
    Severity: usize,
    pub SetSeverity:
        unsafe extern "system" fn(*mut core::ffi::c_void, i32) -> windows_core::HRESULT,
    IconSource: usize,
    SetIconSource: usize,
    IsIconVisible: usize,
    SetIsIconVisible: usize,
    IsClosable: usize,
    pub SetIsClosable:
        unsafe extern "system" fn(*mut core::ffi::c_void, bool) -> windows_core::HRESULT,
    CloseButtonStyle: usize,
    SetCloseButtonStyle: usize,
    CloseButtonCommand: usize,
    SetCloseButtonCommand: usize,
    CloseButtonCommandParameter: usize,
    SetCloseButtonCommandParameter: usize,
    ActionButton: usize,
    pub SetActionButton: unsafe extern "system" fn(
        *mut core::ffi::c_void,
        *mut core::ffi::c_void,
    ) -> windows_core::HRESULT,
    Content: usize,
    SetContent: usize,
    ContentTemplate: usize,
    SetContentTemplate: usize,
    TemplateSettings: usize,
    CloseButtonClick: usize,
    RemoveCloseButtonClick: usize,
    Closing: usize,
    RemoveClosing: usize,
    Closed: usize,
    RemoveClosed: usize,
}
windows_core::imp::define_winrt_interface!(
    IInfoBarStatics,
    IInfoBarStatics_Vtbl,
    0x5fb1e80d_ea5d_57ba_9915_b6782b982aca
);
impl IInfoBarStatics {
    pub fn IsOpenProperty(&self) -> windows_core::Result<DependencyProperty> {
        unsafe {
            let mut result__ = core::mem::zeroed();
            (windows_core::Interface::vtable(self).IsOpenProperty)(
                windows_core::Interface::as_raw(self),
                &mut result__,
            )
            .and_then(|| windows_core::imp::from_abi(result__))
        }
    }
}
#[repr(C)]
pub struct IInfoBarStatics_Vtbl {
    pub base__: windows_core::IInspectable_Vtbl,
    pub IsOpenProperty: unsafe extern "system" fn(
        *mut core::ffi::c_void,
        *mut *mut core::ffi::c_void,
    ) -> windows_core::HRESULT,
    TitleProperty: usize,
    MessageProperty: usize,
    SeverityProperty: usize,
    IconSourceProperty: usize,
    IsIconVisibleProperty: usize,
    IsClosableProperty: usize,
    CloseButtonStyleProperty: usize,
    CloseButtonCommandProperty: usize,
    CloseButtonCommandParameterProperty: usize,
    ActionButtonProperty: usize,
    ContentProperty: usize,
    ContentTemplateProperty: usize,
    TemplateSettingsProperty: usize,
}
windows_core::imp::define_winrt_interface!(
    IFlyout,
    IFlyout_Vtbl,
    0xd4a1eb7d_59b8_5df9_87c3_bd5e3856923f
);
impl IFlyout {
    pub fn SetContent<P0>(&self, a0: P0) -> windows_core::Result<()>
    where
        P0: windows_core::Param<UIElement>,
    {
        unsafe {
            (windows_core::Interface::vtable(self).SetContent)(
                windows_core::Interface::as_raw(self),
                a0.param().abi(),
            )
            .ok()
        }
    }
}
#[repr(C)]
pub struct IFlyout_Vtbl {
    pub base__: windows_core::IInspectable_Vtbl,
    Content: usize,
    pub SetContent: unsafe extern "system" fn(
        *mut core::ffi::c_void,
        *mut core::ffi::c_void,
    ) -> windows_core::HRESULT,
    FlyoutPresenterStyle: usize,
    SetFlyoutPresenterStyle: usize,
}
windows_core::imp::define_winrt_interface!(
    IContentDialogClosingEventArgsExt,
    IContentDialogClosingEventArgsExt_Vtbl,
    0x12782103_3b80_511c_9128_12cb8cdac444
);
impl IContentDialogClosingEventArgsExt {
    pub fn Result(&self) -> windows_core::Result<i32> {
        unsafe {
            let mut result__ = core::mem::zeroed();
            (windows_core::Interface::vtable(self).Result)(
                windows_core::Interface::as_raw(self),
                &mut result__,
            )
            .map(|| result__)
        }
    }
    pub fn SetCancel(&self, a0: bool) -> windows_core::Result<()> {
        unsafe {
            (windows_core::Interface::vtable(self).SetCancel)(
                windows_core::Interface::as_raw(self),
                a0,
            )
            .ok()
        }
    }
}
#[repr(C)]
pub struct IContentDialogClosingEventArgsExt_Vtbl {
    pub base__: windows_core::IInspectable_Vtbl,
    pub Result:
        unsafe extern "system" fn(*mut core::ffi::c_void, *mut i32) -> windows_core::HRESULT,
    Cancel: usize,
    pub SetCancel: unsafe extern "system" fn(*mut core::ffi::c_void, bool) -> windows_core::HRESULT,
    GetDeferral: usize,
}
windows_core::imp::define_winrt_interface!(
    IPropertyValueStaticsExt,
    IPropertyValueStaticsExt_Vtbl,
    0x629bdbc8_d932_4ff4_96b9_8d96c5c1e858
);
impl IPropertyValueStaticsExt {
    pub fn CreateDouble(&self, a0: f64) -> windows_core::Result<windows_core::IInspectable> {
        unsafe {
            let mut result__ = core::mem::zeroed();
            (windows_core::Interface::vtable(self).CreateDouble)(
                windows_core::Interface::as_raw(self),
                a0,
                &mut result__,
            )
            .and_then(|| windows_core::imp::from_abi(result__))
        }
    }
    pub fn CreateBoolean(&self, a0: bool) -> windows_core::Result<windows_core::IInspectable> {
        unsafe {
            let mut result__ = core::mem::zeroed();
            (windows_core::Interface::vtable(self).CreateBoolean)(
                windows_core::Interface::as_raw(self),
                a0,
                &mut result__,
            )
            .and_then(|| windows_core::imp::from_abi(result__))
        }
    }
}
#[repr(C)]
pub struct IPropertyValueStaticsExt_Vtbl {
    pub base__: windows_core::IInspectable_Vtbl,
    CreateEmpty: usize,
    CreateUInt8: usize,
    CreateInt16: usize,
    CreateUInt16: usize,
    CreateInt32: usize,
    CreateUInt32: usize,
    CreateInt64: usize,
    CreateUInt64: usize,
    CreateSingle: usize,
    pub CreateDouble: unsafe extern "system" fn(
        *mut core::ffi::c_void,
        f64,
        *mut *mut core::ffi::c_void,
    ) -> windows_core::HRESULT,
    CreateChar16: usize,
    pub CreateBoolean: unsafe extern "system" fn(
        *mut core::ffi::c_void,
        bool,
        *mut *mut core::ffi::c_void,
    ) -> windows_core::HRESULT,
    CreateString: usize,
    CreateInspectable: usize,
    CreateGuid: usize,
    CreateDateTime: usize,
    CreateTimeSpan: usize,
    CreatePoint: usize,
}
windows_core::imp::define_winrt_interface!(
    IToastNotificationManagerStatics,
    IToastNotificationManagerStatics_Vtbl,
    0x50ac103f_d235_4598_bbef_98fe4d1a3ad4
);
impl IToastNotificationManagerStatics {
    pub fn CreateToastNotifierWithId(&self, a0: &str) -> windows_core::Result<IToastNotifier> {
        unsafe {
            let mut result__ = core::mem::zeroed();
            (windows_core::Interface::vtable(self).CreateToastNotifierWithId)(
                windows_core::Interface::as_raw(self),
                core::mem::transmute_copy(&windows_core::HSTRING::from(a0)),
                &mut result__,
            )
            .and_then(|| windows_core::imp::from_abi(result__))
        }
    }
}
#[repr(C)]
pub struct IToastNotificationManagerStatics_Vtbl {
    pub base__: windows_core::IInspectable_Vtbl,
    CreateToastNotifier: usize,
    pub CreateToastNotifierWithId: unsafe extern "system" fn(
        *mut core::ffi::c_void,
        *mut core::ffi::c_void,
        *mut *mut core::ffi::c_void,
    ) -> windows_core::HRESULT,
    GetTemplateContent: usize,
}
windows_core::imp::define_winrt_interface!(
    IToastNotifier,
    IToastNotifier_Vtbl,
    0x75927b93_03f3_41ec_91d3_6e5bac1b38e7
);
impl IToastNotifier {
    pub fn Show<P0>(&self, a0: P0) -> windows_core::Result<()>
    where
        P0: windows_core::Param<windows_core::IInspectable>,
    {
        unsafe {
            (windows_core::Interface::vtable(self).Show)(
                windows_core::Interface::as_raw(self),
                a0.param().abi(),
            )
            .ok()
        }
    }
}
#[repr(C)]
pub struct IToastNotifier_Vtbl {
    pub base__: windows_core::IInspectable_Vtbl,
    pub Show: unsafe extern "system" fn(
        *mut core::ffi::c_void,
        *mut core::ffi::c_void,
    ) -> windows_core::HRESULT,
    Hide: usize,
    Setting: usize,
    AddToSchedule: usize,
    RemoveFromSchedule: usize,
    GetScheduledToastNotifications: usize,
}
windows_core::imp::define_winrt_interface!(
    IToastNotificationFactory,
    IToastNotificationFactory_Vtbl,
    0x04124b20_82c6_4229_b109_fd9ed4662b53
);
impl IToastNotificationFactory {
    pub fn CreateToastNotification<P0>(
        &self,
        a0: P0,
    ) -> windows_core::Result<windows_core::IInspectable>
    where
        P0: windows_core::Param<windows_core::IInspectable>,
    {
        unsafe {
            let mut result__ = core::mem::zeroed();
            (windows_core::Interface::vtable(self).CreateToastNotification)(
                windows_core::Interface::as_raw(self),
                a0.param().abi(),
                &mut result__,
            )
            .and_then(|| windows_core::imp::from_abi(result__))
        }
    }
}
#[repr(C)]
pub struct IToastNotificationFactory_Vtbl {
    pub base__: windows_core::IInspectable_Vtbl,
    pub CreateToastNotification: unsafe extern "system" fn(
        *mut core::ffi::c_void,
        *mut core::ffi::c_void,
        *mut *mut core::ffi::c_void,
    ) -> windows_core::HRESULT,
}
windows_core::imp::define_winrt_interface!(
    IXmlDocumentIO,
    IXmlDocumentIO_Vtbl,
    0x6cd0e74e_ee65_4489_9ebf_ca43e87ba637
);
impl IXmlDocumentIO {
    pub fn LoadXml(&self, a0: &str) -> windows_core::Result<()> {
        unsafe {
            (windows_core::Interface::vtable(self).LoadXml)(
                windows_core::Interface::as_raw(self),
                core::mem::transmute_copy(&windows_core::HSTRING::from(a0)),
            )
            .ok()
        }
    }
}
#[repr(C)]
pub struct IXmlDocumentIO_Vtbl {
    pub base__: windows_core::IInspectable_Vtbl,
    pub LoadXml: unsafe extern "system" fn(
        *mut core::ffi::c_void,
        *mut core::ffi::c_void,
    ) -> windows_core::HRESULT,
    LoadXmlWithSettings: usize,
    SaveToFileAsync: usize,
}
pub struct NumberBoxClass;
impl windows_core::RuntimeName for NumberBoxClass {
    const NAME: &'static str = "Microsoft.UI.Xaml.Controls.NumberBox";
}
pub struct CalendarDatePickerClass;
impl windows_core::RuntimeName for CalendarDatePickerClass {
    const NAME: &'static str = "Microsoft.UI.Xaml.Controls.CalendarDatePicker";
}
pub struct ExpanderClass;
impl windows_core::RuntimeName for ExpanderClass {
    const NAME: &'static str = "Microsoft.UI.Xaml.Controls.Expander";
}
pub struct InfoBarClass;
impl windows_core::RuntimeName for InfoBarClass {
    const NAME: &'static str = "Microsoft.UI.Xaml.Controls.InfoBar";
}
pub struct ToastNotificationManagerClass;
impl windows_core::RuntimeName for ToastNotificationManagerClass {
    const NAME: &'static str = "Windows.UI.Notifications.ToastNotificationManager";
}
pub struct ToastNotificationClass;
impl windows_core::RuntimeName for ToastNotificationClass {
    const NAME: &'static str = "Windows.UI.Notifications.ToastNotification";
}
pub struct XmlDocumentClass;
impl windows_core::RuntimeName for XmlDocumentClass {
    const NAME: &'static str = "Windows.Data.Xml.Dom.XmlDocument";
}

/// Statiques d'une classe (fabrique d'activation mise en cache par Windows).
pub fn statics<C: windows_core::RuntimeName, I: windows_core::Interface>() -> windows_core::Result<I>
{
    windows_core::factory::<C, I>()
}

/// Instance d'une classe activable sans argument, vue par l'interface `I`.
pub fn activate<C: windows_core::RuntimeName, I: windows_core::Interface>(
) -> windows_core::Result<I> {
    windows_core::factory::<C, windows_core::imp::IGenericFactory>()?.ActivateInstance::<I>()
}
