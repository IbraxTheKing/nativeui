/** Ce que Java écrit `setX(…)`, en propriétés : `button.icon = "save"`. */
package ax.ibr.nativeui.kotlin

import ax.ibr.nativeui.*

private const val WRITE_ONLY = "NativeUI ne relit que ce que l'utilisateur peut changer"

private fun writeOnly(): Nothing = throw UnsupportedOperationException(WRITE_ONLY)

public var Application.quitOnLastWindow: Boolean
    @Deprecated(WRITE_ONLY, level = DeprecationLevel.ERROR) get() = writeOnly()
    set(value) = setQuitOnLastWindow(value)

public var Application.colorScheme: ColorScheme
    @Deprecated(WRITE_ONLY, level = DeprecationLevel.ERROR) get() = writeOnly()
    set(value) = setColorScheme(value)

public var Application.accentColor: Color?
    @Deprecated(WRITE_ONLY, level = DeprecationLevel.ERROR) get() = writeOnly()
    set(value) = setAccentColor(value)

public var Application.clipboardText: String
    @Deprecated(WRITE_ONLY, level = DeprecationLevel.ERROR) get() = writeOnly()
    set(value) = setClipboardText(value)

public var Widget.visible: Boolean
    @Deprecated(WRITE_ONLY, level = DeprecationLevel.ERROR) get() = writeOnly()
    set(value) = setVisible(value)

public var Widget.enabled: Boolean
    @Deprecated(WRITE_ONLY, level = DeprecationLevel.ERROR) get() = writeOnly()
    set(value) = setEnabled(value)

public var Widget.tooltip: String
    @Deprecated(WRITE_ONLY, level = DeprecationLevel.ERROR) get() = writeOnly()
    set(value) = setTooltip(value)

public var Widget.margins: Int
    @Deprecated(WRITE_ONLY, level = DeprecationLevel.ERROR) get() = writeOnly()
    set(value) = setMargins(value)

public var Widget.maximumWidth: Int
    @Deprecated(WRITE_ONLY, level = DeprecationLevel.ERROR) get() = writeOnly()
    set(value) = setMaximumWidth(value)

public var Widget.opacity: Double
    @Deprecated(WRITE_ONLY, level = DeprecationLevel.ERROR) get() = writeOnly()
    set(value) = setOpacity(value)

public var Widget.foreground: Color?
    @Deprecated(WRITE_ONLY, level = DeprecationLevel.ERROR) get() = writeOnly()
    set(value) = setForeground(value)

public var Widget.background: Color?
    @Deprecated(WRITE_ONLY, level = DeprecationLevel.ERROR) get() = writeOnly()
    set(value) = setBackground(value)

public var Widget.cornerRadius: Int
    @Deprecated(WRITE_ONLY, level = DeprecationLevel.ERROR) get() = writeOnly()
    set(value) = setCornerRadius(value)

public var Widget.material: Material
    @Deprecated(WRITE_ONLY, level = DeprecationLevel.ERROR) get() = writeOnly()
    set(value) = setMaterial(value)

public var Widget.name: String
    @Deprecated(WRITE_ONLY, level = DeprecationLevel.ERROR) get() = writeOnly()
    set(value) = setName(value)

public var Widget.inlineStyle: String
    @Deprecated(WRITE_ONLY, level = DeprecationLevel.ERROR) get() = writeOnly()
    set(value) = setInlineStyle(value)

public var Widget.accessibleName: String
    @Deprecated(WRITE_ONLY, level = DeprecationLevel.ERROR) get() = writeOnly()
    set(value) = setAccessibleName(value)

public var Widget.accessibleDescription: String
    @Deprecated(WRITE_ONLY, level = DeprecationLevel.ERROR) get() = writeOnly()
    set(value) = setAccessibleDescription(value)

public var Widget.accessibleRole: AccessibleRole
    @Deprecated(WRITE_ONLY, level = DeprecationLevel.ERROR) get() = writeOnly()
    set(value) = setAccessibleRole(value)

public var Widget.accessibleLabel: Widget
    @Deprecated(WRITE_ONLY, level = DeprecationLevel.ERROR) get() = writeOnly()
    set(value) = setAccessibleLabel(value)

public var Widget.contextMenu: Menu?
    @Deprecated(WRITE_ONLY, level = DeprecationLevel.ERROR) get() = writeOnly()
    set(value) = setContextMenu(value)

public var Layout.spacing: Int
    @Deprecated(WRITE_ONLY, level = DeprecationLevel.ERROR) get() = writeOnly()
    set(value) = setSpacing(value)

public var Layout.homogeneous: Boolean
    @Deprecated(WRITE_ONLY, level = DeprecationLevel.ERROR) get() = writeOnly()
    set(value) = setHomogeneous(value)

public var Window.title: String
    @Deprecated(WRITE_ONLY, level = DeprecationLevel.ERROR) get() = writeOnly()
    set(value) = setTitle(value)

public var Window.subtitle: String
    @Deprecated(WRITE_ONLY, level = DeprecationLevel.ERROR) get() = writeOnly()
    set(value) = setSubtitle(value)

public var Window.child: Widget
    @Deprecated(WRITE_ONLY, level = DeprecationLevel.ERROR) get() = writeOnly()
    set(value) = setChild(value)

public var Window.sidebarVisible: Boolean
    @Deprecated(WRITE_ONLY, level = DeprecationLevel.ERROR) get() = writeOnly()
    set(value) = setSidebarVisible(value)

public var Window.menuBar: List<Menu>
    @Deprecated(WRITE_ONLY, level = DeprecationLevel.ERROR) get() = writeOnly()
    set(value) = setMenuBar(*value.toTypedArray())

public var Window.search: String
    @Deprecated(WRITE_ONLY, level = DeprecationLevel.ERROR) get() = writeOnly()
    set(value) = setSearch(value)

public var Window.acceptFiles: Boolean
    @Deprecated(WRITE_ONLY, level = DeprecationLevel.ERROR) get() = writeOnly()
    set(value) = setAcceptFiles(value)

public var Window.confirmClose: Boolean
    @Deprecated(WRITE_ONLY, level = DeprecationLevel.ERROR) get() = writeOnly()
    set(value) = setConfirmClose(value)

public var Timer.interval: Int
    @Deprecated(WRITE_ONLY, level = DeprecationLevel.ERROR) get() = writeOnly()
    set(value) = setInterval(value)

public var Popover.child: Widget
    @Deprecated(WRITE_ONLY, level = DeprecationLevel.ERROR) get() = writeOnly()
    set(value) = setChild(value)

public var Choice.items: List<String>
    @Deprecated(WRITE_ONLY, level = DeprecationLevel.ERROR) get() = writeOnly()
    set(value) = setItems(*value.toTypedArray())

public var Label.style: TextStyle
    @Deprecated(WRITE_ONLY, level = DeprecationLevel.ERROR) get() = writeOnly()
    set(value) = setStyle(value)

public var Label.tone: Tone
    @Deprecated(WRITE_ONLY, level = DeprecationLevel.ERROR) get() = writeOnly()
    set(value) = setTone(value)

public var Label.wrap: Boolean
    @Deprecated(WRITE_ONLY, level = DeprecationLevel.ERROR) get() = writeOnly()
    set(value) = setWrap(value)

public var Label.elided: Boolean
    @Deprecated(WRITE_ONLY, level = DeprecationLevel.ERROR) get() = writeOnly()
    set(value) = setElided(value)

public var Button.text: String
    @Deprecated(WRITE_ONLY, level = DeprecationLevel.ERROR) get() = writeOnly()
    set(value) = setText(value)

public var Button.icon: String
    @Deprecated(WRITE_ONLY, level = DeprecationLevel.ERROR) get() = writeOnly()
    set(value) = setIcon(value)

public var Button.style: ButtonStyle
    @Deprecated(WRITE_ONLY, level = DeprecationLevel.ERROR) get() = writeOnly()
    set(value) = setStyle(value)

public var Button.checked: Boolean
    @Deprecated(WRITE_ONLY, level = DeprecationLevel.ERROR) get() = writeOnly()
    set(value) = setChecked(value)

public var Button.menu: Menu?
    @Deprecated(WRITE_ONLY, level = DeprecationLevel.ERROR) get() = writeOnly()
    set(value) = setMenu(value)

public var ProgressBar.value: Double
    @Deprecated(WRITE_ONLY, level = DeprecationLevel.ERROR) get() = writeOnly()
    set(value) = setValue(value)

public var NumberField.digits: Int
    @Deprecated(WRITE_ONLY, level = DeprecationLevel.ERROR) get() = writeOnly()
    set(value) = setDigits(value)

public var LineEdit.placeholder: String
    @Deprecated(WRITE_ONLY, level = DeprecationLevel.ERROR) get() = writeOnly()
    set(value) = setPlaceholder(value)

public var InfoBar.text: String
    @Deprecated(WRITE_ONLY, level = DeprecationLevel.ERROR) get() = writeOnly()
    set(value) = setText(value)

public var InfoBar.closable: Boolean
    @Deprecated(WRITE_ONLY, level = DeprecationLevel.ERROR) get() = writeOnly()
    set(value) = setClosable(value)

public var Expander.child: Widget
    @Deprecated(WRITE_ONLY, level = DeprecationLevel.ERROR) get() = writeOnly()
    set(value) = setChild(value)

public var Card.child: Widget
    @Deprecated(WRITE_ONLY, level = DeprecationLevel.ERROR) get() = writeOnly()
    set(value) = setChild(value)

public var Card.padding: Int
    @Deprecated(WRITE_ONLY, level = DeprecationLevel.ERROR) get() = writeOnly()
    set(value) = setPadding(value)

public var Dialog.child: Widget
    @Deprecated(WRITE_ONLY, level = DeprecationLevel.ERROR) get() = writeOnly()
    set(value) = setChild(value)

public var Spinner.active: Boolean
    @Deprecated(WRITE_ONLY, level = DeprecationLevel.ERROR) get() = writeOnly()
    set(value) = setActive(value)

public var CheckBox.text: String
    @Deprecated(WRITE_ONLY, level = DeprecationLevel.ERROR) get() = writeOnly()
    set(value) = setText(value)

public var Icon.tone: Tone
    @Deprecated(WRITE_ONLY, level = DeprecationLevel.ERROR) get() = writeOnly()
    set(value) = setTone(value)

public var TextEdit.wrap: Boolean
    @Deprecated(WRITE_ONLY, level = DeprecationLevel.ERROR) get() = writeOnly()
    set(value) = setWrap(value)

public var ListView.titles: List<String>
    @Deprecated(WRITE_ONLY, level = DeprecationLevel.ERROR) get() = writeOnly()
    set(value) = setTitles(*value.toTypedArray())

public var ScrollArea.child: Widget
    @Deprecated(WRITE_ONLY, level = DeprecationLevel.ERROR) get() = writeOnly()
    set(value) = setChild(value)

public var ScrollArea.followEnd: Boolean
    @Deprecated(WRITE_ONLY, level = DeprecationLevel.ERROR) get() = writeOnly()
    set(value) = setFollowEnd(value)

/** La position choisie, ou `null`. */
public var Choice.selectedIndex: Int?
    get() = current.takeIf { it >= 0 }
    set(value) = setCurrent(value ?: -1)

/** La position choisie, ou `null`. */
public var ListView.selectedIndex: Int?
    get() = current.takeIf { it >= 0 }
    set(value) = setCurrent(value ?: -1)

/** La position choisie, ou `null`. */
public var Tabs.selectedIndex: Int?
    get() = current.takeIf { it >= 0 }
    set(value) = setCurrent(value ?: -1)

public val Layout.size: Int get() = size()

public val ListView.size: Int get() = size()

public val Tabs.size: Int get() = size()
