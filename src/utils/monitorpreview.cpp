// SPDX-License-Identifier: GPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Jeremy Borgman & Contributors

#include "monitorpreview.h"
#include "utils/colorutils.h"
#include "utils/confighandler.h"

#include <QLabel>
#include <QMouseEvent>
#include <QScreen>
#include <QVBoxLayout>

MonitorPreview::MonitorPreview(int monitorIndex,
                               QScreen* screen,
                               const QPixmap& thumbnail,
                               QWidget* parent)
  : QWidget(parent)
  , m_monitorIndex(monitorIndex)
  , m_selected(false)
  , m_mouseHovered(false)
  , m_imageLabel(nullptr)
  , m_keyLabel(nullptr)
  , m_textLabel(nullptr)
{
    QVBoxLayout* layout = new QVBoxLayout(this);
    layout->setContentsMargins(10, 10, 10, 10);
    layout->setSpacing(10);

    m_imageLabel = new QLabel(this);
    m_imageLabel->setAlignment(Qt::AlignCenter);
    m_imageLabel->setPixmap(thumbnail);
    m_imageLabel->setScaledContents(false);

    if (m_monitorIndex < 9) {
        m_keyLabel =
          new QLabel(QString::number(m_monitorIndex + 1), m_imageLabel);
        m_keyLabel->setAlignment(Qt::AlignCenter);
        m_keyLabel->setFixedSize(28, 28);
        m_keyLabel->move(8, 8);
        m_keyLabel->raise();
        m_keyLabel->setAttribute(Qt::WA_TransparentForMouseEvents);
    }

    const QString labelText =
      tr("Monitor %1  ·  %2  ·  %3×%4")
        .arg(m_monitorIndex + 1)
        .arg(screen->name())
        .arg(screen->geometry().width())
        .arg(screen->geometry().height());
    m_textLabel = new QLabel(labelText, this);
    m_textLabel->setAlignment(Qt::AlignCenter);

    layout->addWidget(m_imageLabel);
    layout->addWidget(m_textLabel);

    m_uiColor = ConfigHandler().uiColor();
    m_contrastColor = ColorUtils::contrastColor(m_uiColor);

    updateStyle();
}

void MonitorPreview::mousePressEvent(QMouseEvent* event)
{
    Q_UNUSED(event)
    emit monitorSelected(m_monitorIndex);
}

void MonitorPreview::enterEvent(QEnterEvent* event)
{
    Q_UNUSED(event)
    m_mouseHovered = true;
    updateStyle();
}

void MonitorPreview::leaveEvent(QEvent* event)
{
    Q_UNUSED(event)
    m_mouseHovered = false;
    updateStyle();
}

void MonitorPreview::setSelected(bool selected)
{
    if (m_selected == selected) {
        return;
    }

    m_selected = selected;
    updateStyle();
}

void MonitorPreview::updateStyle()
{
    // Modern card look: dark surface, accent ring on hover / keyboard focus.
    const bool highlighted = m_selected || m_mouseHovered;
    const QColor accent = m_uiColor;
    const QString ring =
      highlighted ? QStringLiteral("rgba(%1, %2, %3, 255)")
                      .arg(accent.red())
                      .arg(accent.green())
                      .arg(accent.blue())
                  : QStringLiteral("rgba(255, 255, 255, 28)");

    m_textLabel->setStyleSheet(
      QStringLiteral("QLabel { color: rgba(255,255,255,%1); "
                     "background: transparent; padding: 2px; "
                     "font-size: 11pt; }")
        .arg(highlighted ? 255 : 190));

    m_imageLabel->setStyleSheet(
      QStringLiteral("QLabel { background-color: #0E0F12; border: 3px solid "
                     "%1; border-radius: 12px; padding: 4px; }")
        .arg(ring));

    if (m_keyLabel) {
        m_keyLabel->setStyleSheet(
          QStringLiteral("QLabel { color: white; font-weight: 600; "
                         "background-color: %1; border-radius: 14px; }")
            .arg(highlighted ? accent.name() : QStringLiteral("#2A2D35")));
    }
    setCursor(Qt::PointingHandCursor);
}
