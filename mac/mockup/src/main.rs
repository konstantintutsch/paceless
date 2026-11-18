use slint::Model;

slint::include_modules!();

fn main() -> Result<(), slint::PlatformError> {
    #[cfg(target_os = "macos")]
    slint::BackendSelector::new()
        .with_winit_window_attributes_hook(|attributes| {
            use slint::winit_030::winit::platform::macos::WindowAttributesExtMacOS;
            attributes
                .with_titlebar_transparent(true)
                .with_fullsize_content_view(true)
                .with_title_hidden(true)
        })
        .select()?;

    let mockup = Mockup::new()?;
    let weak = mockup.as_weak();
    mockup.global::<Mock>().on_move(move |from, to| {
        let mockup = weak.unwrap();
        let mock = mockup.global::<Mock>();
        let mut tasks: Vec<Task> = mock.get_tasks().iter().collect();
        let task = tasks.remove(from as usize);
        tasks.insert(to as usize, task);
        mock.set_tasks(std::rc::Rc::new(slint::VecModel::from(tasks)).into());
    });
    let weak = mockup.as_weak();
    mockup.global::<Mock>().on_plan_move(move |from_day, from, to_day, to| {
        let mockup = weak.unwrap();
        let mock = mockup.global::<Mock>();
        let mut plan: Vec<PlanDay> = mock.get_plan().iter().collect();
        let mut days: Vec<Vec<Task>> = plan.iter().map(|day| day.tasks.iter().collect()).collect();
        let task = days[from_day as usize].remove(from as usize);
        // The target index counts the moved task when it stays in its day.
        let to = if from_day == to_day && to > from { to - 1 } else { to };
        days[to_day as usize].insert(to as usize, task);
        for (day, tasks) in plan.iter_mut().zip(days) {
            day.tasks = std::rc::Rc::new(slint::VecModel::from(tasks)).into();
        }
        mock.set_plan(std::rc::Rc::new(slint::VecModel::from(plan)).into());
    });
    let weak = mockup.as_weak();
    mockup.global::<Mock>().on_plan_add(move |day, task| {
        let mockup = weak.unwrap();
        let mock = mockup.global::<Mock>();
        let mut plan: Vec<PlanDay> = mock.get_plan().iter().collect();
        let entry = &mut plan[day as usize];
        let mut tasks: Vec<Task> = entry.tasks.iter().collect();
        tasks.push(task);
        entry.tasks = std::rc::Rc::new(slint::VecModel::from(tasks)).into();
        mock.set_plan(std::rc::Rc::new(slint::VecModel::from(plan)).into());
    });
    let weak = mockup.as_weak();
    mockup.global::<Mock>().on_add(move |task, top| {
        let mockup = weak.unwrap();
        let mock = mockup.global::<Mock>();
        let mut tasks: Vec<Task> = mock.get_tasks().iter().collect();
        let index = if top { mock.get_current() as usize } else { tasks.len() };
        tasks.insert(index, task);
        mock.set_tasks(std::rc::Rc::new(slint::VecModel::from(tasks)).into());
    });
    mockup.global::<Language>().on_select(|index| {
        let language = match index {
            1 => "en",
            2 => "de",
            _ if sys_locale::get_locale().unwrap().starts_with("de") => "de",
            _ => "en",
        };
        slint::select_bundled_translation(language).unwrap();
    });

    #[cfg(target_os = "macos")]
    {
        use slint::winit_030::WinitWindowAccessor;
        let mockup = mockup.as_weak();
        slint::spawn_local(async move {
            unified_toolbar(&mockup.unwrap().window().winit_window().await.unwrap());
        })
        .unwrap();
    }

    mockup.run()
}

// An empty unified toolbar makes the title bar as tall as the tab row and centers the traffic lights in it.
#[cfg(target_os = "macos")]
fn unified_toolbar(window: &slint::winit_030::winit::window::Window) {
    use objc2::MainThreadMarker;
    use objc2_app_kit::{NSTitlebarSeparatorStyle, NSToolbar, NSView, NSWindowToolbarStyle};
    use slint::winit_030::winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};

    let RawWindowHandle::AppKit(handle) = window.window_handle().unwrap().as_raw() else {
        unreachable!()
    };
    let view = unsafe { handle.ns_view.cast::<NSView>().as_ref() };
    let ns_window = view.window().unwrap();
    let toolbar = NSToolbar::new(MainThreadMarker::new().unwrap());
    ns_window.setToolbar(Some(&toolbar));
    ns_window.setToolbarStyle(NSWindowToolbarStyle::Unified);
    ns_window.setTitlebarSeparatorStyle(NSTitlebarSeparatorStyle::None);
}
