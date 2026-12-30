/**
 * NativeUI pour Java : des interfaces natives sous Windows, Linux et macOS.
 *
 * <pre>{@code
 * try (Application app = new Application("org.exemple.bonjour")) {
 *     Button button = new Button("Appuyer");
 *     button.onClicked(() -> System.out.println("Merci !"));
 *     Window window = new Window("Bonjour");
 *     window.setChild(button);
 *     window.show();
 *     app.run();
 * }
 * }</pre>
 *
 * Tout s'appelle depuis le thread qui a créé l'application, sauf {@link Application#post}.
 */
@NullMarked
package ax.ibr.nativeui;

import org.jspecify.annotations.NullMarked;
