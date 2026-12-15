// SPDX-License-Identifier: GPL-3.0-or-later
// SPDX-FileCopyrightText: 2017-2019 Alejandro Sirgo Rica & Contributors

#include "flameshot.h"
#include "core/flameshotdaemon.h"
#if defined(MYSHOOT_USE_QHOTKEY)
#include "qhotkey.h"
#endif

#include <QTimer>

#if defined(Q_OS_MACOS)
#include <malloc/malloc.h>
#elif defined(Q_OS_WIN)
#ifndef NOMINMAX
#define NOMINMAX
#endif
#include <windows.h>
#elif defined(__GLIBC__)
#include <malloc.h>
#endif

#if defined(Q_OS_MACOS)
#include <CoreGraphics/CoreGraphics.h>
#include <objc/message.h>

namespace {

constexpr long NSApplicationActivationPolicyAccessory = 1;

id sharedNSApp()
{
    auto sharedApp = reinterpret_cast<id (*)(id, SEL)>(objc_msgSend);
    return sharedApp(reinterpret_cast<id>(objc_getClass("NSApplication")),
                     sel_registerName("sharedApplication"));
}

// MyShoot lives only in the menu bar. LSUIElement in Info.plist already keeps
// it out of the Dock and the app switcher; setting the policy at runtime too
// covers a binary started outside its bundle. The policy is never switched
// back to "regular", so no window can make a Dock icon appear.
void makeMenuBarOnlyApp()
{
    auto setPolicy = reinterpret_cast<void (*)(id, SEL, long)>(objc_msgSend);
    setPolicy(sharedNSApp(),
              sel_registerName("setActivationPolicy:"),
              NSApplicationActivationPolicyAccessory);
}

// An accessory app is not brought to the front when it opens a window, so
// activate it explicitly before showing Settings or a dialog.
void bringAppToFront()
{
    id app = sharedNSApp();
    auto responds = reinterpret_cast<BOOL (*)(id, SEL, SEL)>(objc_msgSend);
    SEL activate = sel_registerName("activate"); // macOS 14+
    if (responds(app, sel_registerName("respondsToSelector:"), activate)) {
        reinterpret_cast<void (*)(id, SEL)>(objc_msgSend)(app, activate);
    } else {
        reinterpret_cast<void (*)(id, SEL, BOOL)>(objc_msgSend)(
          app, sel_registerName("activateIgnoringOtherApps:"), YES);
    }
}

// NSMainMenuWindowLevel (24) + 2: above the menu bar, its status items and
// the Dock, but below pop-up menus so Qt menus remain visible.
constexpr long captureWindowLevel = 26;

// Qt::WindowStaysOnTopHint maps to NSFloatingWindowLevel, which is below the
// menu bar and the Dock, so they would cover parts of the capture overlay.
void raiseAboveMenuBar(QWidget* widget)
{
    auto getWindow = reinterpret_cast<id (*)(id, SEL)>(objc_msgSend);
    auto setLevel = reinterpret_cast<void (*)(id, SEL, long)>(objc_msgSend);
    auto nsView = reinterpret_cast<id>(widget->winId());
    id nsWindow = getWindow(nsView, sel_registerName("window"));
    if (nsWindow != nullptr) {
        setLevel(nsWindow, sel_registerName("setLevel:"), captureWindowLevel);
    }
}

} // namespace
#endif

#include "config/cacheutils.h"
#include "config/configresolver.h"
#include "config/configwindow.h"
#include "core/qguiappcurrentscreen.h"
#include "utils/abstractlogger.h"
#include "utils/confighandler.h"
#include "utils/screengrabber.h"
#include "widgets/capture/capturewidget.h"

#include <QApplication>
#include <QDesktopServices>
#include <QMessageBox>
#include <QPushButton>
#include <QScreen>
#include <QThread>
#include <QUrl>

namespace {
// A capture holds a few full-resolution copies of the screen. Once the capture
// window is gone, hand that freed memory back to the OS so the idle background
// process stays small instead of keeping it cached in the allocator.
void releaseFreedMemory()
{
#if defined(Q_OS_MACOS)
    malloc_zone_pressure_relief(nullptr, 0);
#elif defined(Q_OS_WIN)
    HeapCompact(GetProcessHeap(), 0);
    SetProcessWorkingSetSize(GetCurrentProcess(),
                             static_cast<SIZE_T>(-1),
                             static_cast<SIZE_T>(-1));
#elif defined(__GLIBC__)
    malloc_trim(0);
#endif
}
} // namespace

Flameshot::Flameshot()
  : m_captureWindow(nullptr)
#if defined(MYSHOOT_USE_QHOTKEY)
  , m_hotkeyCapture(nullptr)
#endif
{
    qApp->setStyleSheet(CaptureButton::globalStyleSheet());
#if defined(Q_OS_MACOS)
    makeMenuBarOnlyApp();
#endif
}

/**
 * Register the global capture shortcut: Cmd+Shift+X on macOS and
 * Ctrl+Shift+X on Windows and Linux (X11). On Wayland, global shortcuts
 * must be bound in the desktop settings to `myshoot gui`.
 */
void Flameshot::registerGlobalHotkey()
{
#if defined(MYSHOOT_USE_QHOTKEY)
    if (m_hotkeyCapture != nullptr) {
        return;
    }
#if defined(Q_OS_UNIX) && !defined(Q_OS_MACOS)
    if (QGuiApplication::platformName() != QLatin1String("xcb")) {
        AbstractLogger::info(AbstractLogger::Stderr)
          << "Global hotkey is only available on X11. Bind `myshoot gui` to "
             "Ctrl+Shift+X in your desktop keyboard settings.";
        return;
    }
#endif
    m_hotkeyCapture = new QHotkey(
      QKeySequence(ConfigHandler().shortcut("TAKE_SCREENSHOT")), true, this);
    if (!m_hotkeyCapture->isRegistered()) {
        AbstractLogger::warning()
          << tr("Could not register the global capture shortcut. Another "
                "application may already be using it.");
    }
    QObject::connect(m_hotkeyCapture,
                     &QHotkey::activated,
                     qApp,
                     [this]() { gui(); });
#endif
}

CaptureRequest Flameshot::clipboardRequest(uint delay)
{
    CaptureRequest req(CaptureRequest::GRAPHICAL_MODE, delay);
    req.addTask(CaptureRequest::COPY);
    return req;
}

Flameshot* Flameshot::instance()
{
    static Flameshot c;
    return &c;
}

#if defined(Q_OS_MACOS)
namespace {
// Without Screen Recording permission macOS hands back only black pixels, so
// stop and explain instead of showing an empty capture. This also happens
// after an update: macOS ties the permission to the exact app build.
bool ensureScreenRecordingPermission()
{
    if (CGPreflightScreenCaptureAccess()) {
        return true;
    }
    CGRequestScreenCaptureAccess();

    bringAppToFront();
    QMessageBox box;
    box.setIcon(QMessageBox::Information);
    box.setWindowTitle(QObject::tr("MyShoot"));
    box.setText(QObject::tr("MyShoot needs Screen Recording permission."));
    box.setInformativeText(QObject::tr(
      "Open System Settings > Privacy & Security > Screen & System Audio "
      "Recording and turn on MyShoot. If it is already on (for example "
      "after an update), remove it with the minus button and add it "
      "again. Then quit and reopen MyShoot."));
    QPushButton* open =
      box.addButton(QObject::tr("Open Settings"), QMessageBox::AcceptRole);
    box.addButton(QMessageBox::Close);
    box.exec();
    if (box.clickedButton() == open) {
        QDesktopServices::openUrl(
          QUrl(QStringLiteral("x-apple.systempreferences:com.apple.preference."
                              "security?Privacy_ScreenCapture")));
    }
    return false;
}
} // namespace
#endif

CaptureWidget* Flameshot::gui(const CaptureRequest& req)
{
#if defined(Q_OS_MACOS)
    if (!ensureScreenRecordingPermission()) {
        emit captureFailed();
        return nullptr;
    }
#endif
    if (!resolveAnyConfigErrors()) {
        return nullptr;
    }

    CaptureRequest request = req;
    if (request.captureMode() == CaptureRequest::GRAPHICAL_MODE &&
        request.initialSelection().isNull() &&
        ConfigHandler().saveLastRegion()) {
        request.setInitialSelection(getLastRegion());
    }

#if defined(Q_OS_MACOS)
    // This is required on MacOS because of Mission Control. If you'll switch to
    // another Desktop you cannot take a new screenshot from the tray, you have
    // to switch back to the MyShoot Desktop manually. It is not obvious and a
    // large number of users are confused and report a bug.
    if (m_captureWindow != nullptr) {
        m_captureWindow->close();
        delete m_captureWindow;
        m_captureWindow = nullptr;
    }
#endif

    if (nullptr == m_captureWindow) {
        // Close any open modal dialog first (it would block the capture).
        int timeout = 5000; // 5 seconds
        const int delay = 100;
        QWidget* modalWidget = nullptr;
        for (; timeout >= 0; timeout -= delay) {
            modalWidget = qApp->activeModalWidget();
            if (nullptr == modalWidget) {
                break;
            }
            modalWidget->close();
            modalWidget->deleteLater();
            QThread::msleep(delay);
        }
        if (timeout < 0) {
            QMessageBox::warning(
              nullptr, tr("Error"), tr("Unable to close active modal widgets"));
            return nullptr;
        }

        m_captureWindow = new CaptureWidget(request);
        connect(m_captureWindow, &QObject::destroyed, this, []() {
            QTimer::singleShot(500, []() { releaseFreedMemory(); });
        });

#ifdef Q_OS_WIN
        m_captureWindow->show();
#elif defined(Q_OS_MACOS)
        if (ConfigHandler().useNativeFullscreen()) {
            m_captureWindow->showFullScreen();
        } else {
            m_captureWindow->show();
            raiseAboveMenuBar(m_captureWindow);
        }
        bringAppToFront();
        m_captureWindow->activateWindow();
        m_captureWindow->raise();
#else
        m_captureWindow->showFullScreen();
//        m_captureWindow->show(); // For CaptureWidget Debugging under Linux
#endif
        return m_captureWindow;
    } else {
        emit captureFailed();
        return nullptr;
    }
}

void Flameshot::config()
{
    if (!resolveAnyConfigErrors()) {
        return;
    }

    if (m_configWindow == nullptr) {
        m_configWindow = new ConfigWindow();
        m_configWindow->show();
        // Call show() first, otherwise the correct geometry cannot be fetched
        // for centering the window on the screen
        QRect position = m_configWindow->frameGeometry();
        QScreen* currentScreen = QGuiAppCurrentScreen().currentScreen();
        position.moveCenter(currentScreen->availableGeometry().center());
        m_configWindow->move(position.topLeft());
    }
#if defined(Q_OS_MACOS)
    bringAppToFront();
#endif
    m_configWindow->raise();
    m_configWindow->activateWindow();
}

void Flameshot::setOrigin(Origin origin)
{
    m_origin = origin;
}

Flameshot::Origin Flameshot::origin()
{
    return m_origin;
}

/**
 * @brief Prompt the user to resolve config errors if necessary.
 * @return Whether errors were resolved.
 */
bool Flameshot::resolveAnyConfigErrors()
{
    bool resolved = true;
    ConfigHandler confighandler;
    if (!confighandler.checkUnrecognizedSettings() ||
        !confighandler.checkSemantics()) {
        auto* resolver = new ConfigResolver();
        QObject::connect(
          resolver, &ConfigResolver::rejected, [resolver, &resolved]() {
              resolved = false;
              resolver->deleteLater();
              if (origin() == CLI) {
                  exit(1);
              }
          });
        QObject::connect(
          resolver, &ConfigResolver::accepted, [resolver, &resolved]() {
              resolved = true;
              resolver->close();
              resolver->deleteLater();
              // Ensure that the dialog is closed before starting capture
              qApp->processEvents();
          });
        resolver->exec();
        qApp->processEvents();
    }
    return resolved;
}

void Flameshot::requestCapture(const CaptureRequest& request)
{
    if (!resolveAnyConfigErrors()) {
        return;
    }

    // MyShoot only offers the interactive (graphical) capture mode and
    // always delivers the result to the clipboard.
    CaptureRequest req = request;
    req.addTask(CaptureRequest::COPY);
    QTimer::singleShot(req.delay(), this, [this, req]() { gui(req); });
}

void Flameshot::exportCapture(const QPixmap& capture,
                              QRect& selection,
                              const CaptureRequest& req)
{
    Q_UNUSED(selection)
    // No files are ever written. The only export target is the clipboard.
    if (req.tasks() & CaptureRequest::COPY) {
        FlameshotDaemon::copyToClipboard(capture);
    }
    emit captureTaken(capture);
}

// STATIC ATTRIBUTES
Flameshot::Origin Flameshot::m_origin = Flameshot::DAEMON;
