// SPDX-License-Identifier: GPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Harith Dilshan (h4rithd)

#include "pinwidget.h"

#include <QApplication>
#include <QClipboard>
#include <QContextMenuEvent>
#include <QKeyEvent>
#include <QMenu>
#include <QPainter>
#include <QWheelEvent>

namespace {
constexpr int kMargin = 8; // room for the shadow-like border
constexpr qreal kMinScale = 0.2;
constexpr qreal kMaxScale = 4.0;
} // namespace

PinWidget::PinWidget(const QPixmap& pixmap, const QRect& logicalGeometry)
  : QWidget(nullptr)
  , m_pixmap(pixmap)
  , m_baseSize(logicalGeometry.size())
{
    setAttribute(Qt::WA_DeleteOnClose);
    setAttribute(Qt::WA_TranslucentBackground);
    setAttribute(Qt::WA_QuitOnClose, false);
    setWindowFlags(Qt::WindowStaysOnTopHint | Qt::FramelessWindowHint |
                   Qt::Tool);
    setWindowTitle(tr("MyShoot pin"));
    setCursor(Qt::OpenHandCursor);
    setToolTip(tr("Drag to move, scroll to zoom, double-click to close"));

    // Appear exactly where the selection was.
    setGeometry(logicalGeometry.adjusted(-kMargin, -kMargin, kMargin, kMargin));
}

void PinWidget::paintEvent(QPaintEvent*)
{
    QPainter p(this);
    p.setRenderHint(QPainter::Antialiasing);
    p.setRenderHint(QPainter::SmoothPixmapTransform);
    const QRectF img = QRectF(rect()).adjusted(kMargin, kMargin, -kMargin,
                                               -kMargin);
    // Soft outline so a white capture stays visible on a white page.
    for (int i = kMargin; i > 0; --i) {
        p.setPen(QPen(QColor(0, 0, 0, 6 + (kMargin - i) * 3), 1));
        p.setBrush(Qt::NoBrush);
        p.drawRoundedRect(img.adjusted(-i, -i, i, i), 4 + i, 4 + i);
    }
    p.setPen(QPen(QColor(61, 126, 255, 200), 1));
    p.drawPixmap(img.toRect(), m_pixmap);
    p.drawRect(img.adjusted(-0.5, -0.5, 0.5, 0.5));
}

void PinWidget::mousePressEvent(QMouseEvent* e)
{
    if (e->button() == Qt::LeftButton) {
        m_dragOffset = e->globalPosition().toPoint() - pos();
        setCursor(Qt::ClosedHandCursor);
    }
}

void PinWidget::mouseMoveEvent(QMouseEvent* e)
{
    if (e->buttons() & Qt::LeftButton) {
        move(e->globalPosition().toPoint() - m_dragOffset);
    } else {
        setCursor(Qt::OpenHandCursor);
    }
}

void PinWidget::mouseDoubleClickEvent(QMouseEvent*)
{
    close();
}

void PinWidget::applyScale(qreal scale, const QPointF& anchor)
{
    scale = qBound(kMinScale, scale, kMaxScale);
    if (qFuzzyCompare(scale, m_scale)) {
        return;
    }
    const QSize newSize = (QSizeF(m_baseSize) * scale).toSize() +
                          QSize(2 * kMargin, 2 * kMargin);
    // Keep the point under the cursor in place while zooming.
    const QPointF rel(anchor.x() / width(), anchor.y() / height());
    const QPoint topLeft =
      pos() + QPoint(qRound(rel.x() * (width() - newSize.width())),
                     qRound(rel.y() * (height() - newSize.height())));
    m_scale = scale;
    setGeometry(QRect(topLeft, newSize));
    update();
}

void PinWidget::wheelEvent(QWheelEvent* e)
{
    const int dy = e->angleDelta().y();
    if (dy != 0) {
        applyScale(m_scale * (dy > 0 ? 1.1 : 1 / 1.1), e->position());
    }
    e->accept();
}

void PinWidget::keyPressEvent(QKeyEvent* e)
{
    if (e->key() == Qt::Key_Escape) {
        close();
    } else if (e->matches(QKeySequence::Copy)) {
        QApplication::clipboard()->setPixmap(m_pixmap);
    } else if (e->key() == Qt::Key_0) {
        applyScale(1.0, QPointF(width() / 2.0, height() / 2.0));
    }
}

void PinWidget::contextMenuEvent(QContextMenuEvent* e)
{
    QMenu menu(this);
    menu.addAction(tr("Copy"), this, [this]() {
        QApplication::clipboard()->setPixmap(m_pixmap);
    });
    menu.addAction(tr("Actual size"), this, [this]() {
        applyScale(1.0, QPointF(width() / 2.0, height() / 2.0));
    });
    menu.addSeparator();
    menu.addAction(tr("Close"), this, &QWidget::close);
    menu.exec(e->globalPos());
}
