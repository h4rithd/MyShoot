// SPDX-License-Identifier: GPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Harith Dilshan (h4rithd)

#pragma once

#include <QPixmap>
#include <QWidget>

// A capture pinned on top of everything. Drag to move, scroll to zoom,
// double-click or Esc to close, right-click for Copy and Close.
class PinWidget : public QWidget
{
    Q_OBJECT
public:
    PinWidget(const QPixmap& pixmap, const QRect& logicalGeometry);

protected:
    void paintEvent(QPaintEvent* event) override;
    void mousePressEvent(QMouseEvent* event) override;
    void mouseMoveEvent(QMouseEvent* event) override;
    void mouseDoubleClickEvent(QMouseEvent* event) override;
    void wheelEvent(QWheelEvent* event) override;
    void keyPressEvent(QKeyEvent* event) override;
    void contextMenuEvent(QContextMenuEvent* event) override;

private:
    void applyScale(qreal scale, const QPointF& anchor);

    QPixmap m_pixmap;
    QSize m_baseSize;
    qreal m_scale = 1.0;
    QPoint m_dragOffset;
};
