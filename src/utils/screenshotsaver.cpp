// SPDX-License-Identifier: GPL-3.0-or-later
// SPDX-FileCopyrightText: 2017-2019 Alejandro Sirgo Rica & Contributors

#include "screenshotsaver.h"
#include "core/flameshotdaemon.h"
#include "utils/abstractlogger.h"
#include "utils/confighandler.h"
#include "utils/desktopinfo.h"
#include "utils/globalvalues.h"

#include <QApplication>
#include <QBuffer>
#include <QClipboard>
#include <QDebug>
#include <QGuiApplication>
#include <QImageWriter>
#include <QMimeData>
#include <QPixmap>
#include <QPointer>
#include <QTimer>

#if USE_WAYLAND_CLIPBOARD
#include <KSystemClipboard>
#endif

#if defined(Q_OS_MACOS)
#include <QUtiMimeConverter>

namespace {
// Qt has no native pasteboard mapping for image/png, so it would publish it
// under com.trolltech.anymime.*, which only Qt apps can read. This converter
// exposes the encoded bytes as public.png.
class PngUtiConverter : public QUtiMimeConverter
{
public:
    QString utiForMime(const QString& mime) const override
    {
        return mime == QLatin1String("image/png") ? QStringLiteral("public.png")
                                                  : QString();
    }

    QString mimeForUti(const QString& uti) const override
    {
        return uti == QLatin1String("public.png") ? QStringLiteral("image/png")
                                                  : QString();
    }

    QList<QByteArray> convertFromMime(const QString& mime,
                                      const QVariant& data,
                                      const QString& uti) const override
    {
        if (!canConvert(mime, uti)) {
            return {};
        }
        return { data.toByteArray() };
    }

    QVariant convertToMime(const QString& mime,
                           const QList<QByteArray>& data,
                           const QString& uti) const override
    {
        if (!canConvert(mime, uti) || data.isEmpty()) {
            return {};
        }
        return data.first();
    }
};

// Converters must be created after QGuiApplication; the instance registers
// itself globally and lives for the rest of the process.
void ensurePngUtiConverter()
{
    static PngUtiConverter converter;
}
} // namespace
#endif

// Put the capture on the clipboard as lossless PNG bytes (native resolution).
void saveToClipboardMime(const QPixmap& capture, const QString& imageType)
{
    const QImage image = capture.toImage();
    QByteArray array;
    QBuffer buffer{ &array };
    QImageWriter imageWriter{ &buffer, imageType.toUpper().toUtf8() };
    if (!imageWriter.write(image)) {
        AbstractLogger::error()
          << QObject::tr("Error while saving to clipboard");
        return;
    }

    auto* mimeData = new QMimeData();
#if defined(Q_OS_MACOS)
    // Publish the encoded bytes first (as public.png) so apps pick them over
    // TIFF, then setImageData for a public.tiff fallback.
    ensurePngUtiConverter();
    mimeData->setData("image/" + imageType, array);
    mimeData->setImageData(image);
    QApplication::clipboard()->setMimeData(mimeData);
#elif defined(USE_WAYLAND_CLIPBOARD)
    if (QGuiApplication::platformName() == "wayland") {
        mimeData->setImageData(image);
        mimeData->setData(QStringLiteral("x-kde-force-image-copy"),
                          QByteArray());
        KSystemClipboard::instance()->setMimeData(mimeData,
                                                  QClipboard::Clipboard);
    } else {
        mimeData->setData("image/" + imageType, array);
        QApplication::clipboard()->setMimeData(mimeData);
    }
#else
    mimeData->setData("image/" + imageType, array);
    QApplication::clipboard()->setMimeData(mimeData);
#endif
}

// If data is saved to the clipboard before the notification is sent via
// dbus, the application freezes.
void saveToClipboard(const QPixmap& capture)
{
    // MyShoot never writes screenshots to disk: clipboard only.
#if defined(Q_OS_MACOS) || defined(Q_OS_WIN)
    // No pop-up for every capture here; errors still notify.
    AbstractLogger::info(AbstractLogger::Stderr)
      << QObject::tr("Screenshot copied to clipboard.");
#else
    AbstractLogger() << QObject::tr("Screenshot copied to clipboard.");
#endif
#if defined(Q_OS_MACOS)
    // On macOS, setPixmap uses lazy clipboard which fails when the
    // process exits ("Cannot keep promise"). Always use serialized bytes.
    saveToClipboardMime(capture, "png");
#else
#if defined(Q_OS_UNIX)
    if (DesktopInfo().waylandDetected()) {
        saveToClipboardMime(capture, "png");
    } else {
        QApplication::clipboard()->setPixmap(capture);
    }
#else
    QApplication::clipboard()->setPixmap(capture);
#endif
#endif
}

class ClipboardWatcherMimeData : public QMimeData
{
public:
    ClipboardWatcherMimeData(const QImage& img, QWidget* owner)
      : m_image(img)
      , m_owner(owner)
    {}

protected:
    QStringList formats() const override
    {
        return { QStringLiteral("image/png"),
                 QStringLiteral("application/x-qt-image") };
    }

    QVariant retrieveData(const QString& mimeType,
                          QMetaType type) const override
    {
        if (mimeType == QLatin1String("application/x-qt-image")) {
            notifyOwner();
            return QVariant::fromValue(m_image);
        }
        if (mimeType == QLatin1String("image/png")) {
            QByteArray ba;
            QBuffer buffer(&ba);
            buffer.open(QIODevice::WriteOnly);
            m_image.save(&buffer, "PNG");
            notifyOwner();
            return ba;
        }
        auto result = QMimeData::retrieveData(mimeType, type);
        if (result.isValid())
            notifyOwner();
        return result;
    }

private:
    void notifyOwner() const
    {
        if (m_notified || m_owner.isNull())
            return;
        m_notified = true;
        AbstractLogger::info() << QObject::tr("Screenshot copied to clipboard.");
        QPointer<QWidget> guard = m_owner;
        QTimer::singleShot(0, [guard]() {
            if (guard)
                guard->close();
        });
    }

    QImage m_image;
    mutable bool m_notified{ false };
    QPointer<QWidget> m_owner;
};

bool saveToClipboardGnomeWorkaround(const QPixmap& pixmap, QWidget* keepAlive)
{
    auto* mimeData = new ClipboardWatcherMimeData(pixmap.toImage(), keepAlive);
    QClipboard* clipboard = QGuiApplication::clipboard();
    clipboard->setMimeData(mimeData);

    keepAlive->hide();

    // Safety net: force close after 500ms if compositor never fetches
    QTimer::singleShot(500, keepAlive, [keepAlive]() {
        qWarning() << "GNOME workaround timed out, compositor did not request "
                      "clipboard data within 500ms. Force closing.";
        if (keepAlive)
            keepAlive->close();
    });

    return true;
}
