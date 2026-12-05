// SPDX-License-Identifier: GPL-3.0-or-later
// SPDX-FileCopyrightText: 2017-2019 Alejandro Sirgo Rica & Contributors

#include "capturebutton.h"
#include "utils/colorutils.h"
#include "utils/globalvalues.h"

#include "utils/confighandler.h"

CaptureButton::CaptureButton(QWidget* parent)
  : QPushButton(parent)
{
    init();
}

CaptureButton::CaptureButton(const QString& text, QWidget* parent)
  : QPushButton(text, parent)
{
    init();
}

CaptureButton::CaptureButton(const QIcon& icon,
                             const QString& text,
                             QWidget* parent)
  : QPushButton(icon, text, parent)
{
    init();
}

void CaptureButton::init()
{
    setCursor(Qt::ArrowCursor);
    setFocusPolicy(Qt::NoFocus);
}

QString CaptureButton::globalStyleSheet()
{
    return CaptureButton(nullptr).styleSheet();
}

// MyShoot dock style: flat rounded squares, white icons, a soft hover and
// an accent fill for the active tool.
QString CaptureButton::styleSheet() const
{
    const QColor accent = ConfigHandler().uiColor();
    const QString radius = QString::number(GlobalValues::buttonBaseSize() / 4);
    QString sheet =
      "CaptureButton { border: none; border-radius: %1px; padding: 3px 8px;"
      " background-color: transparent; color: white; }"
      "CaptureToolButton { padding: 0; }"
      "CaptureButton:hover { background-color: rgba(255, 255, 255, 30); }"
      "CaptureButton:pressed { background-color: rgba(255, 255, 255, 50); }";
    if (m_active) {
        sheet += QStringLiteral("CaptureButton, CaptureButton:hover {"
                                " background-color: %1; }")
                   .arg(accent.name());
    }
    return sheet.arg(radius);
}

void CaptureButton::setColor(const QColor& c)
{
    m_mainColor = c;
    setStyleSheet(styleSheet());
}

void CaptureButton::setActive(bool active)
{
    m_active = active;
    setStyleSheet(styleSheet());
}

QColor CaptureButton::m_mainColor;
