// SPDX-License-Identifier: GPL-3.0-or-later
// SPDX-FileCopyrightText: 2017-2019 Alejandro Sirgo Rica & Contributors
//
// Screen capture: grabs the screen(s) and, with several monitors, shows the
// "choose a monitor" picker. macOS and Windows grab one screen at a time;
// Linux takes the whole desktop through the xdg portal (or X11) and crops.

#include "screengrabber.h"
#include "core/qguiappcurrentscreen.h"
#include "utils/abstractlogger.h"
#include "utils/confighandler.h"
#include "utils/monitorpreview.h"

#include <QEventLoop>
#include <QFrame>
#include <QGuiApplication>
#include <QHBoxLayout>
#include <QImageReader>
#include <QKeyEvent>
#include <QLabel>
#include <QPixmap>
#include <QScreen>
#include <QVBoxLayout>
#include <QWidget>
#include <algorithm>

#if !(defined(Q_OS_MACOS) || defined(Q_OS_WIN))
#include "request.h"
#include <QDBusConnection>
#include <QDBusConnectionInterface>
#include <QDBusInterface>
#include <QDBusMessage>
#include <QFile>
#include <QPainter>
#include <QTimer>
#include <QUrl>
#include <QUuid>
#endif

bool ScreenGrabber::m_monitorSelectionActive = false;

ScreenGrabber::ScreenGrabber(QObject* parent)
  : QObject(parent)
  , m_selectedMonitor(-1)
  , m_highlightedMonitorPreview(-1)
  , m_monitorSelectionLoop(nullptr)
  , m_userCancelled(false)
{
    // Allow decoding large screenshots (multi-monitor, 4K+, HiDPI). The
    // default limit is 128 MB; 1 GB is plenty.
    QImageReader::setAllocationLimit(1024);
}

QPixmap ScreenGrabber::grabEntireDesktop(bool& ok, int preSelectedMonitor)
{
    ok = true;
    const QList<QScreen*> screens = QGuiApplication::screens();
    if (screens.isEmpty()) {
        ok = false;
        return QPixmap();
    }

#if defined(Q_OS_MACOS) || defined(Q_OS_WIN)
    // Grab only the monitor that is needed (each may have its own scale).
    // With several monitors and no preference, grab them all and let the
    // user pick one.
    int target = -1;
    if (preSelectedMonitor >= 0 && preSelectedMonitor < screens.size()) {
        target = preSelectedMonitor;
    } else if (screens.size() == 1 || ConfigHandler().captureActiveMonitor()) {
        target = static_cast<int>(std::max<qsizetype>(
          0, screens.indexOf(QGuiAppCurrentScreen().currentScreen())));
    }

    if (target >= 0) {
        m_selectedMonitor = target;
        return grabScreen(screens[target]);
    }

    QList<QPixmap> grabs;
    for (QScreen* screen : screens) {
        grabs.append(grabScreen(screen));
    }
    target = runMonitorSelection(grabs);
    if (target < 0) {
        ok = false;
        return QPixmap();
    }
    return grabs[target];
#else
    QPixmap screenshot = unixScreenshot(ok);
    if (!ok) {
        return QPixmap();
    }
    if (preSelectedMonitor >= 0 && preSelectedMonitor < screens.size()) {
        m_selectedMonitor = preSelectedMonitor;
        return cropToMonitor(screenshot, preSelectedMonitor);
    }
    return selectMonitorAndCrop(screenshot, ok);
#endif
}

#if defined(Q_OS_MACOS) || defined(Q_OS_WIN)
QPixmap ScreenGrabber::grabScreen(QScreen* screen)
{
#if defined(Q_OS_MACOS)
    const QRect geom = screen->geometry();
    QPixmap p =
      screen->grabWindow(0, geom.x(), geom.y(), geom.width(), geom.height());
#else
    QPixmap p = screen->grabWindow(0);
#endif
    p.setDevicePixelRatio(screen->devicePixelRatio());
    return p;
}
#endif

QScreen* ScreenGrabber::getSelectedScreen() const
{
    const QList<QScreen*> screens = QGuiApplication::screens();

    if ((m_selectedMonitor < 0) || (m_selectedMonitor >= screens.size())) {
        return nullptr;
    }

    return screens[m_selectedMonitor];
}

/**
 * Show the "choose a monitor" picker and block until the user picks one.
 * @param perMonitor one screenshot per QGuiApplication::screens() index.
 * @return the chosen monitor index, or -1 when cancelled.
 */
int ScreenGrabber::runMonitorSelection(const QList<QPixmap>& perMonitor)
{
    if (m_monitorSelectionActive) {
        AbstractLogger::error()
          << tr("Screenshot already in progress, please wait for the current "
                "screenshot to complete");
        return -1;
    }

    m_monitorSelectionActive = true;
    m_selectedMonitor = -1;
    m_userCancelled = false;
    QWidget* container = createMonitorPreviews(perMonitor);

    QEventLoop loop;
    m_monitorSelectionLoop = &loop;
    loop.exec();
    m_monitorSelectionLoop = nullptr;

    delete container;
    m_monitorPreviews.clear();
    m_highlightedMonitorPreview = -1;
    m_monitorSelectionActive = false;

    if (m_selectedMonitor < 0 && m_userCancelled) {
        AbstractLogger::info() << tr("Screenshot cancelled");
    }
    return m_selectedMonitor;
}

QWidget* ScreenGrabber::createMonitorPreviews(const QList<QPixmap>& perMonitor)
{
    const QList<QScreen*> screens = QGuiApplication::screens();
    m_monitorPreviews.clear();
    m_highlightedMonitorPreview = -1;

    QWidget* monitorPreviews = new QWidget(
      nullptr, Qt::Window | Qt::FramelessWindowHint | Qt::WindowStaysOnTopHint);
    monitorPreviews->setAttribute(Qt::WA_TranslucentBackground);
    monitorPreviews->setObjectName(QStringLiteral("monitorPicker"));
    monitorPreviews->setStyleSheet(
      "QWidget { background-color: transparent; }"
      "QFrame#monitorPickerPanel { background-color: rgba(20, 21, 26, 240);"
      " border: 1px solid rgba(255, 255, 255, 24); border-radius: 18px; }");
    monitorPreviews->installEventFilter(this); // For ESC key handling
    monitorPreviews->setFocusPolicy(Qt::StrongFocus);

    // Rounded dark panel: title, hint, then one card per monitor.
    auto* outer = new QVBoxLayout(monitorPreviews);
    outer->setContentsMargins(0, 0, 0, 0);
    auto* panel = new QFrame(monitorPreviews);
    panel->setObjectName(QStringLiteral("monitorPickerPanel"));
    outer->addWidget(panel);
    auto* panelLayout = new QVBoxLayout(panel);
    panelLayout->setContentsMargins(24, 20, 24, 20);
    panelLayout->setSpacing(14);
    auto* title = new QLabel(tr("Choose a monitor"), panel);
    title->setStyleSheet(QStringLiteral(
      "QLabel { color: white; font-size: 15pt; font-weight: 600; }"));
    auto* hint = new QLabel(
      tr("Click a screen, press its number, or use the arrow keys and Enter. "
         "Esc cancels."),
      panel);
    hint->setStyleSheet(QStringLiteral(
      "QLabel { color: rgba(255,255,255,150); font-size: 10pt; }"));
    panelLayout->addWidget(title);
    panelLayout->addWidget(hint);
    auto* containerLayout = new QHBoxLayout();
    containerLayout->setSpacing(18);
    panelLayout->addLayout(containerLayout);

    // Build list of screen indices sorted by X position (left to right)
    QList<int> sortedIndices;
    for (int i = 0; i < screens.size(); ++i) {
        sortedIndices.append(i);
    }
    std::sort(
      sortedIndices.begin(), sortedIndices.end(), [&screens](int a, int b) {
          return screens[a]->geometry().x() < screens[b]->geometry().x();
      });

    for (int i : sortedIndices) {
        QScreen* screen = screens[i];

        QPixmap thumbnail = perMonitor.value(i).scaled(
          400, 250, Qt::KeepAspectRatio, Qt::SmoothTransformation);
        thumbnail.setDevicePixelRatio(1.0);

        MonitorPreview* preview =
          new MonitorPreview(i, screen, thumbnail, panel);

        connect(preview,
                &MonitorPreview::monitorSelected,
                this,
                [this](int index) { selectMonitor(index); });

        m_monitorPreviews.append(preview);
        containerLayout->addWidget(preview);
    }

    int initialPreviewIndex = 0;
    QScreen* currentScreen = QGuiAppCurrentScreen().currentScreen();
    int currentMonitorIndex = screens.indexOf(currentScreen);
    int currentPreviewIndex = previewIndexForMonitor(currentMonitorIndex);
    if (currentPreviewIndex >= 0) {
        initialPreviewIndex = currentPreviewIndex;
    }
    setHighlightedMonitorPreview(initialPreviewIndex);

    monitorPreviews->adjustSize();

    QScreen* hostScreen = currentScreen ? currentScreen
                                        : QGuiApplication::primaryScreen();
    QRect screenGeometry = hostScreen->geometry();
    QPoint center = screenGeometry.center();
    monitorPreviews->move(center.x() - monitorPreviews->width() / 2,
                          center.y() - monitorPreviews->height() / 2);

    monitorPreviews->show();
    monitorPreviews->raise();
    monitorPreviews->activateWindow();
    monitorPreviews->setFocus(Qt::ActiveWindowFocusReason);
    return monitorPreviews;
}

void ScreenGrabber::cancelMonitorSelection()
{
    m_selectedMonitor = -1;
    m_userCancelled = true;
    if (m_monitorSelectionLoop) {
        m_monitorSelectionLoop->quit();
    }
}

void ScreenGrabber::moveHighlightedMonitorPreview(int offset)
{
    if (m_monitorPreviews.isEmpty()) {
        return;
    }

    int nextPreviewIndex = m_highlightedMonitorPreview;
    if (nextPreviewIndex < 0) {
        nextPreviewIndex = 0;
    } else {
        nextPreviewIndex += offset;
    }

    setHighlightedMonitorPreview(nextPreviewIndex);
}

int ScreenGrabber::previewIndexForMonitor(int monitorIndex) const
{
    for (int i = 0; i < m_monitorPreviews.size(); ++i) {
        if (m_monitorPreviews[i]->monitorIndex() == monitorIndex) {
            return i;
        }
    }

    return -1;
}

void ScreenGrabber::selectHighlightedMonitorPreview()
{
    if (m_highlightedMonitorPreview < 0 ||
        m_highlightedMonitorPreview >= m_monitorPreviews.size()) {
        return;
    }

    selectMonitor(
      m_monitorPreviews[m_highlightedMonitorPreview]->monitorIndex());
}

void ScreenGrabber::selectMonitor(int monitorIndex)
{
    m_selectedMonitor = monitorIndex;
    if (m_monitorSelectionLoop) {
        m_monitorSelectionLoop->quit();
    }
}

void ScreenGrabber::setHighlightedMonitorPreview(int previewIndex)
{
    if (m_monitorPreviews.isEmpty()) {
        m_highlightedMonitorPreview = -1;
        return;
    }

    const int previewCount = m_monitorPreviews.size();
    int normalizedIndex = previewIndex % previewCount;
    if (normalizedIndex < 0) {
        normalizedIndex += previewCount;
    }

    for (int i = 0; i < previewCount; ++i) {
        m_monitorPreviews[i]->setSelected(i == normalizedIndex);
    }
    m_highlightedMonitorPreview = normalizedIndex;
}

bool ScreenGrabber::eventFilter(QObject* obj, QEvent* event)
{
    if (event->type() == QEvent::Close) {
        cancelMonitorSelection();
        return true;
    }
    if (event->type() == QEvent::KeyPress) {
        QKeyEvent* keyEvent = static_cast<QKeyEvent*>(event);
        switch (keyEvent->key()) {
            case Qt::Key_Escape:
                cancelMonitorSelection();
                return true;
            case Qt::Key_Left:
            case Qt::Key_Up:
            case Qt::Key_Backtab:
                moveHighlightedMonitorPreview(-1);
                return true;
            case Qt::Key_Right:
            case Qt::Key_Down:
            case Qt::Key_Tab:
                moveHighlightedMonitorPreview(1);
                return true;
            case Qt::Key_Return:
            case Qt::Key_Enter:
            case Qt::Key_Space:
                selectHighlightedMonitorPreview();
                return true;
            default:
                if (keyEvent->key() >= Qt::Key_1 &&
                    keyEvent->key() <= Qt::Key_9) {
                    int monitorIndex = keyEvent->key() - Qt::Key_1;
                    if (previewIndexForMonitor(monitorIndex) >= 0) {
                        selectMonitor(monitorIndex);
                    }
                    return true;
                }
        }
    }
    return QObject::eventFilter(obj, event);
}

#if !(defined(Q_OS_MACOS) || defined(Q_OS_WIN))
ScreenGrabber::PortalStatus ScreenGrabber::freeDesktopPortal(
  QPixmap& res,
  QString& errorDetail)
{
    auto* connectionInterface = QDBusConnection::sessionBus().interface();
    auto service = QStringLiteral("org.freedesktop.portal.Desktop");

    if (!connectionInterface->isServiceRegistered(service)) {
        errorDetail =
          tr("Could not locate the `org.freedesktop.portal.Desktop` service");
        return PortalStatus::Unavailable;
    }

    QDBusInterface screenshotInterface(
      service,
      QStringLiteral("/org/freedesktop/portal/desktop"),
      QStringLiteral("org.freedesktop.portal.Screenshot"));

    // unique token
    QString token =
      QUuid::createUuid().toString().remove('-').remove('{').remove('}');

    // premake interface
    auto* request = new OrgFreedesktopPortalRequestInterface(
      service,
      "/org/freedesktop/portal/desktop/request/" +
        QDBusConnection::sessionBus().baseService().remove(':').replace('.',
                                                                        '_') +
        "/" + token,
      QDBusConnection::sessionBus(),
      this);

    QEventLoop loop;

    const auto onPortalResponse = [&res, &loop, this](uint status,
                                                      const QVariantMap& map) {
        if (status == 0) {
            // Parse this as URI to handle unicode properly. Only a local
            // file is accepted, and the portal's leftover file is deleted
            // only once it has been read as the image we asked for.
            const QUrl uri(map.value("uri").toString());
            if (uri.isLocalFile()) {
                const QString path = uri.toLocalFile();
                res = QPixmap(path);
                if (!res.isNull()) {
                    QFile::remove(path);
                }
            }
        }
        loop.quit();
    };

    // prevent racy situations and listen before calling screenshot
    QMetaObject::Connection conn = QObject::connect(
      request, &org::freedesktop::portal::Request::Response, onPortalResponse);

    bool timedOut = false;
    QTimer timeout;
    timeout.setSingleShot(true);
    timeout.setInterval(15000); // 15 second timeout

    QObject::connect(&timeout, &QTimer::timeout, &loop, [&loop, &timedOut]() {
        timedOut = true;
        loop.quit();
    });
    timeout.start();

    // Build a non-empty parent_window handle. xdg-desktop-portal-gnome
    // (>= 46) rejects an empty string with "Failed to associate portal
    // window with parent window ''" and the Screenshot request fails.
    // On X11 we pass a real x11:<hex> handle from an offscreen QWidget.
    // On Wayland we fall back to an empty string inside a wayland: prefix
    // (xdg-desktop-portal-gnome treats unknown handles as no-parent and
    // proceeds, instead of rejecting outright).
    QString parentWindow;
    QWidget parentDummy;
    parentDummy.setAttribute(Qt::WA_DontShowOnScreen, true);
    parentDummy.resize(1, 1);
    parentDummy.show();
    if (QGuiApplication::platformName() == QLatin1String("wayland")) {
        parentWindow = QStringLiteral("wayland:");
    } else {
        parentWindow =
          QStringLiteral("x11:0x%1").arg(parentDummy.winId(), 0, 16);
    }

    QDBusMessage reply = screenshotInterface.call(
      QStringLiteral("Screenshot"),
      parentWindow,
      QMap<QString, QVariant>({ { "handle_token", QVariant(token) },
                                { "interactive", QVariant(false) } }));

    if (reply.type() == QDBusMessage::ErrorMessage) {
        // No backend provides org.freedesktop.portal.Screenshot (or the
        // portal rejected the request outright); the Response signal will
        // never arrive, so fail now instead of waiting for the timeout.
        QObject::disconnect(conn);
        request->deleteLater();
        errorDetail =
          tr("The `org.freedesktop.portal.Screenshot` request failed: %1")
            .arg(reply.errorMessage());
        return PortalStatus::Unavailable;
    }

    loop.exec();
    timeout.stop();
    QObject::disconnect(conn);
    request->Close().waitForFinished();
    request->deleteLater();

    if (timedOut) {
        errorDetail =
          tr("The xdg-desktop-portal backend did not respond. "
             "If you are on wayland make sure an xdg-desktop-portal backend "
             "for your desktop is "
             "installed and properly configured.\n \n"
             "If on X11 enable Legacy X11 method in the General Settings");
        return PortalStatus::Failed;
    }

    if (res.isNull()) {
        return PortalStatus::Failed;
    }

    return PortalStatus::Success;
}

QPixmap ScreenGrabber::unixScreenshot(bool& ok)
{
    QPixmap screenshot;

    if (!m_info.waylandDetected() && ConfigHandler().useX11LegacyScreenshot()) {
        screenshot = x11LegacyScreenshot();
        ok = !screenshot.isNull();
        if (!ok) {
            AbstractLogger::error() << tr("Unable to capture screen");
        }
        return screenshot;
    }

    QString portalError;
    const PortalStatus status = freeDesktopPortal(screenshot, portalError);
    ok = status == PortalStatus::Success;

    if (status == PortalStatus::Unavailable && !m_info.waylandDetected()) {
        // The portal cannot take screenshots here, which is common on X11
        // window managers such as i3 or XMonad, so take the native X11
        // grab instead.
        AbstractLogger::info(AbstractLogger::Stderr | AbstractLogger::LogFile)
          << tr("Screenshot portal unavailable, using direct X11 capture");
        screenshot = x11LegacyScreenshot();
        ok = !screenshot.isNull();
    }

    if (!ok) {
        if (!portalError.isEmpty()) {
            AbstractLogger::error() << portalError;
        }
        AbstractLogger::error() << tr("Unable to capture screen");
    }

    return screenshot;
}

QPixmap ScreenGrabber::selectMonitorAndCrop(const QPixmap& fullScreenshot,
                                            bool& ok)
{
    ok = true;

    // If there's only one monitor, skip selection
    const QList<QScreen*> screens = QGuiApplication::screens();
    if (screens.size() == 1) {
        m_selectedMonitor = 0;
        return cropToMonitor(fullScreenshot, 0);
    }

    // Capture Active Monitor: auto-select monitor under cursor
    if (ConfigHandler().captureActiveMonitor()) {
        if (m_info.waylandDetected()) {
            AbstractLogger::error()
              << tr("Capture Active Monitor is not supported on Wayland due to "
                    "Wayland security model.");
            ok = false;
            return QPixmap();
        }

        QGuiAppCurrentScreen screenFinder;
        QScreen* cursorScreen = screenFinder.currentScreen();
        int monitorIndex = screens.indexOf(cursorScreen);
        if (monitorIndex >= 0) {
            m_selectedMonitor = monitorIndex;
            return cropToMonitor(fullScreenshot, monitorIndex);
        }
        // Fall through to manual selection if screen lookup fails
    }

    QList<QPixmap> perMonitor;
    for (int i = 0; i < screens.size(); ++i) {
        perMonitor.append(cropToMonitor(fullScreenshot, i));
    }
    int chosen = runMonitorSelection(perMonitor);
    if (chosen >= 0) {
        m_selectedMonitor = chosen;
        return perMonitor[chosen];
    }
    ok = false;
    return fullScreenshot;
}

QPixmap ScreenGrabber::cropToMonitor(const QPixmap& fullScreenshot,
                                     int monitorIndex)
{
    // The portal (and the X11 fallback) return the whole desktop: cut out the
    // chosen monitor using logical geometry scaled to the image size.
    const QList<QScreen*> screens = QGuiApplication::screens();
    if (monitorIndex < 0 || monitorIndex >= screens.size()) {
        return fullScreenshot;
    }

    QScreen* targetScreen = screens[monitorIndex];
    const QRect targetGeometry = targetScreen->geometry();
    const qreal targetDpr = targetScreen->devicePixelRatio();

    QRect total;
    for (QScreen* screen : screens) {
        total = total.united(screen->geometry());
    }
    if (total.isEmpty()) {
        return fullScreenshot;
    }

    const qreal scaleX = qreal(fullScreenshot.width()) / total.width();
    const qreal scaleY = qreal(fullScreenshot.height()) / total.height();
    QRect cropRect(qRound((targetGeometry.x() - total.x()) * scaleX),
                   qRound((targetGeometry.y() - total.y()) * scaleY),
                   qRound(targetGeometry.width() * scaleX),
                   qRound(targetGeometry.height() * scaleY));
    cropRect = cropRect.intersected(fullScreenshot.rect());
    if (cropRect.isEmpty()) {
        AbstractLogger::warning()
          << tr("Crop rect is empty, returning full screenshot");
        return fullScreenshot;
    }

    QPixmap cropped = fullScreenshot.copy(cropRect);
    // Rescale when the image scale does not match the monitor's own DPR.
    if (qAbs(scaleX - targetDpr) > 0.01) {
        cropped = cropped.scaled(qRound(targetGeometry.width() * targetDpr),
                                 qRound(targetGeometry.height() * targetDpr),
                                 Qt::IgnoreAspectRatio,
                                 Qt::SmoothTransformation);
    }
    cropped.setDevicePixelRatio(targetDpr);
    return cropped;
}

QPixmap ScreenGrabber::x11LegacyScreenshot()
{
    const QList<QScreen*> screens = QGuiApplication::screens();

    if (screens.isEmpty()) {
        return QPixmap();
    }

    if (screens.size() == 1) {
        QScreen* screen = screens.first();
        QPixmap p = screen->grabWindow(0);
        p.setDevicePixelRatio(screen->devicePixelRatio());
        return p;
    }

    // Composite all screens using logical geometry.
    // On i3 (tested) DPR is uniform so we don't need the per-screen
    // physical pixel math that the Windows backend does. Not sure if this is
    // true for other DE's like xmonad.
    QRect totalGeom;
    for (QScreen* s : screens) {
        totalGeom = totalGeom.united(s->geometry());
    }

    qreal dpr = screens.first()->devicePixelRatio();
    QPixmap desktop(qRound(totalGeom.width() * dpr),
                    qRound(totalGeom.height() * dpr));
    desktop.setDevicePixelRatio(dpr);
    desktop.fill(Qt::black);

    QPainter painter(&desktop);
    for (QScreen* s : screens) {
        QPixmap p = s->grabWindow(0);
        QPoint offset = s->geometry().topLeft() - totalGeom.topLeft();
        painter.drawPixmap(offset, p);
    }
    painter.end();

    return desktop;
}
#endif
