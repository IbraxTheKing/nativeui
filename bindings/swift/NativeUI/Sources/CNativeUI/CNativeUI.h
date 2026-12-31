/* L'en-tête du dépôt ; tools/empaqueter_swift.py le remplace par une copie à côté. */
#include "../../../../../crates/nativeui-ffi/include/nativeui.h"

/* Ce qu'une boucle d'événements appelle pour servir la file principale de
 * Dispatch, comme le font CoreFoundation et Foundation. */
#if defined(__linux__)
int _dispatch_get_main_queue_port_4CF(void);
void _dispatch_main_queue_callback_4CF(void *ignored);
#elif defined(_WIN32)
void *_dispatch_get_main_queue_port_4CF(void);
void _dispatch_main_queue_callback_4CF(void *ignored);
#endif
