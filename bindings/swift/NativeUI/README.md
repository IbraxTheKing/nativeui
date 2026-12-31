# NativeUI pour Swift

Des interfaces natives depuis Swift : AppKit sous macOS, GTK 4 sous Linux, WinUI 3 sous Windows.
Swift 6.0 ou plus récent.

```swift
import NativeUI

try Application.run(id: "org.exemple.bonjour") { _ in
    let button = Button("Appuyer")
    button.onClicked { button.text("Merci !") }
    Window("Bonjour").child(button).show()
}
```

Guide : <https://github.com/IbraxTheKing/nativeui/blob/main/docs/ffi/swift.md>
