// SPDX-License-Identifier: GPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 MyShoot contributors

#include "colordot.h"
#include "utils/globalvalues.h"

#include <QMouseEvent>
#include <QPainter>

ColorDot::ColorDot(const QColor& color, QWidget* parent)
  : QWidget(parent)
  , m_color(color)
{
    const int size = GlobalValues::buttonBaseSize();
    resize(size, size);
    setCursor(Qt::PointingHandCursor);
    setToolTip(color.name(QColor::HexRgb).toUpper());
}

void ColorDot::setSelected(bool selected)
{
    if (m_selected != selected) {
        m_selected = selected;
        update();
    }
}

void ColorDot::paintEvent(QPaintEvent*)
{
    QPainter p(this);
    p.setRenderHint(QPainter::Antialiasing);

    const QRectF r = QRectF(rect()).adjusted(0.5, 0.5, -0.5, -0.5);
    const qreal side = qMin(r.width(), r.height());
    const QPointF c = r.center();

    if (m_hovered && !m_selected) {
        p.setPen(Qt::NoPen);
        p.setBrush(QColor(255, 255, 255, 28));
        p.drawRoundedRect(r, side * 0.25, side * 0.25);
    }

    // Selection ring
    if (m_selected) {
        QPen ring(QColor(255, 255, 255, 230));
        ring.setWidthF(2.0);
        p.setPen(ring);
        p.setBrush(Qt::NoBrush);
        p.drawEllipse(c, side * 0.36, side * 0.36);
    }

    // Swatch (thin outline keeps black/white visible on the dark dock)
    const qreal radius = side * (m_selected ? 0.25 : 0.27);
    p.setPen(QPen(QColor(255, 255, 255, 70), 1.0));
    p.setBrush(m_color);
    p.drawEllipse(c, radius, radius);
}

void ColorDot::mousePressEvent(QMouseEvent* event)
{
    if (event->button() == Qt::LeftButton) {
        emit picked(m_color);
    }
    event->accept();
}

void ColorDot::enterEvent(QEnterEvent*)
{
    m_hovered = true;
    update();
}

void ColorDot::leaveEvent(QEvent*)
{
    m_hovered = false;
    update();
}
