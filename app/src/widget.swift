// WidgetKit has no Objective-C interface, the app reloads the widget through this
import WidgetKit

@_cdecl("paceless_reload_widgets")
public func reloadWidgets() {
    WidgetCenter.shared.reloadAllTimelines()
}
