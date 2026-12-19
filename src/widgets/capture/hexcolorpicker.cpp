// SPDX-License-Identifier: GPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Harith Dilshan (h4rithd)

#include "hexcolorpicker.h"
#include "utils/pathinfo.h"

#include <QIcon>
#include <QKeyEvent>
#include <QLinearGradient>
#include <QLineEdit>
#include <QMouseEvent>
#include <QPainter>
#include <QPainterPath>
#include <QRegularExpressionValidator>

namespace {
constexpr int kPad = 12;
constexpr int kWidth = 232;
constexpr int kSvHeight = 132;
constexpr int kHueHeight = 12;
constexpr int kRow = 28;
constexpr int kSwatch = 20;
constexpr int kMaxRecent = 8;
const QColor kPanel(24, 25, 30, 245);
const QColor kBorder(255, 255, 255, 30);
const QColor kMuted(139, 143, 154);

QString hexOf(const QColor& c)
{
    return c.name(QColor::HexRgb).toUpper();
}
} // namespace

HexColorPicker::HexColorPicker(QWidget* parent)
  : QWidget(parent)
{
    setAttribute(Qt::WA_NoMousePropagation);
    setCursor(Qt::ArrowCursor);
    setFocusPolicy(Qt::StrongFocus);

    const int inner = kWidth - 2 * kPad;
    m_svRect = QRect(kPad, kPad, inner, kSvHeight);
    m_hueRect = QRect(kPad, m_svRect.bottom() + 9, inner, kHueHeight);
    const int rowY = m_hueRect.bottom() + 11;
    m_previewRect = QRect(kPad, rowY, kRow, kRow);
    m_eyeRect = QRect(kWidth - kPad - kRow, rowY, kRow, kRow);

    m_hex = new QLineEdit(this);
    m_hex->setGeometry(m_previewRect.right() + 9,
                       rowY,
                       m_eyeRect.left() - m_previewRect.right() - 18,
                       kRow);
    m_hex->setMaxLength(7);
    m_hex->setValidator(new QRegularExpressionValidator(
      QRegularExpression(QStringLiteral("#?[0-9A-Fa-f]{0,6}")), m_hex));
    m_hex->setStyleSheet(QStringLiteral(
      "QLineEdit { background: #111216; color: #E8E9EE; border: 1px solid "
      "#33363F; border-radius: 6px; padding: 0 8px; font-family: Menlo, "
      "Consolas, monospace; font-size: 12px; selection-background-color: "
      "#3D7EFF; } QLineEdit:focus { border-color: #3D7EFF; }"));
    connect(m_hex, &QLineEdit::textEdited, this, [this](const QString& text) {
        QString t = text.trimmed();
        if (!t.startsWith('#')) {
            t.prepend('#');
        }
        if (t.size() == 7) {
            const QColor c(t);
            if (c.isValid()) {
                m_color = c;
                m_color.getHsvF(&m_h, &m_s, &m_v);
                if (m_h < 0) {
                    m_h = 0;
                }
                update();
                emit colorChanged(m_color);
            }
        }
    });
    connect(m_hex, &QLineEdit::returnPressed, this, [this]() {
        syncHexField();
        emit accepted(m_color);
    });

    setRecent({});
    setColor(QColor(168, 85, 247));
}

void HexColorPicker::setRecent(const QVector<QColor>& recent)
{
    m_recent = recent.mid(0, kMaxRecent);
    m_recentRects.clear();
    const int y = m_previewRect.bottom() + 30;
    for (int i = 0; i < m_recent.size(); ++i) {
        m_recentRects << QRect(kPad + i * (kSwatch + 6), y, kSwatch, kSwatch);
    }
    const int bottom = m_recent.isEmpty() ? m_previewRect.bottom()
                                          : y + kSwatch;
    resize(kWidth, bottom + kPad);
    update();
}

void HexColorPicker::setColor(const QColor& color)
{
    if (!color.isValid()) {
        return;
    }
    m_color = color.toRgb();
    m_color.getHsvF(&m_h, &m_s, &m_v);
    if (m_h < 0) {
        m_h = 0; // achromatic colours report hue -1
    }
    syncHexField();
    update();
}

void HexColorPicker::popupNear(const QRect& anchor)
{
    auto* host = parentWidget();
    const QRect area = host ? host->rect() : QRect();
    int x = anchor.center().x() - width() / 2;
    int y = anchor.top() - height() - 8;
    if (y < area.top() + 4) {
        y = anchor.bottom() + 8;
    }
    if (!area.isNull()) {
        x = qBound(area.left() + 4, x, area.right() - width() - 4);
        y = qBound(area.top() + 4, y, area.bottom() - height() - 4);
    }
    move(x, y);
    show();
    raise();
    focusHex();
}

void HexColorPicker::focusHex()
{
    m_hex->setFocus();
    m_hex->selectAll(); // the first key typed replaces the old value
}

void HexColorPicker::syncHexField()
{
    m_hex->setText(hexOf(m_color));
}

void HexColorPicker::applyHsv()
{
    m_color = QColor::fromHsvF(m_h, m_s, m_v);
    syncHexField();
    update();
    emit colorChanged(m_color);
}

void HexColorPicker::buildSatValImage()
{
    const int hue = qRound(m_h * 359);
    if (hue == m_svImageHue && !m_svImage.isNull()) {
        return;
    }
    m_svImageHue = hue;
    const int w = m_svRect.width(), h = m_svRect.height();
    m_svImage = QImage(w, h, QImage::Format_RGB32);
    for (int y = 0; y < h; ++y) {
        auto* line = reinterpret_cast<QRgb*>(m_svImage.scanLine(y));
        const qreal v = 1.0 - qreal(y) / (h - 1);
        for (int x = 0; x < w; ++x) {
            line[x] = QColor::fromHsvF(m_h, qreal(x) / (w - 1), v).rgb();
        }
    }
}

void HexColorPicker::paintEvent(QPaintEvent*)
{
    QPainter p(this);
    p.setRenderHint(QPainter::Antialiasing);

    // Panel
    p.setPen(QPen(kBorder, 1));
    p.setBrush(kPanel);
    p.drawRoundedRect(QRectF(rect()).adjusted(0.5, 0.5, -0.5, -0.5), 12, 12);

    // Saturation / brightness square
    buildSatValImage();
    QPainterPath sv;
    sv.addRoundedRect(QRectF(m_svRect), 6, 6);
    p.save();
    p.setClipPath(sv);
    p.drawImage(m_svRect.topLeft(), m_svImage);
    p.restore();
    const QPointF svDot(m_svRect.left() + m_s * (m_svRect.width() - 1),
                        m_svRect.top() + (1 - m_v) * (m_svRect.height() - 1));
    p.setBrush(Qt::NoBrush);
    p.setPen(QPen(Qt::black, 3));
    p.drawEllipse(svDot, 6, 6);
    p.setPen(QPen(Qt::white, 1.5));
    p.drawEllipse(svDot, 6, 6);

    // Hue bar
    QLinearGradient hue(m_hueRect.topLeft(), m_hueRect.topRight());
    for (int i = 0; i <= 6; ++i) {
        hue.setColorAt(i / 6.0, QColor::fromHsvF(qMin(i / 6.0, 0.9999), 1, 1));
    }
    p.setPen(Qt::NoPen);
    p.setBrush(hue);
    p.drawRoundedRect(QRectF(m_hueRect), kHueHeight / 2.0, kHueHeight / 2.0);
    const qreal hx = m_hueRect.left() + m_h * m_hueRect.width();
    p.setBrush(QColor::fromHsvF(m_h, 1, 1));
    p.setPen(QPen(Qt::white, 2));
    p.drawEllipse(QPointF(hx, m_hueRect.center().y() + 0.5), 7, 7);

    // Preview swatch
    p.setPen(QPen(kBorder, 1));
    p.setBrush(m_color);
    p.drawRoundedRect(QRectF(m_previewRect).adjusted(0.5, 0.5, -0.5, -0.5),
                      6, 6);

    // Eyedropper button
    p.setBrush(QColor(255, 255, 255, 18));
    p.drawRoundedRect(QRectF(m_eyeRect).adjusted(0.5, 0.5, -0.5, -0.5), 6, 6);
    QIcon(PathInfo::whiteIconPath() + "colorize.svg")
      .paint(&p, m_eyeRect.adjusted(6, 6, -6, -6));

    // Recent colours
    if (!m_recent.isEmpty()) {
        p.setPen(kMuted);
        QFont f = font();
        f.setPixelSize(10);
        p.setFont(f);
        p.drawText(QRect(kPad, m_previewRect.bottom() + 10, 120, 16),
                   Qt::AlignLeft | Qt::AlignVCenter,
                   tr("Recent"));
        for (int i = 0; i < m_recent.size(); ++i) {
            p.setPen(QPen(kBorder, 1));
            p.setBrush(m_recent[i]);
            p.drawEllipse(QRectF(m_recentRects[i]).adjusted(1, 1, -1, -1));
        }
    }
}

void HexColorPicker::updateFromPoint(const QPoint& pos)
{
    if (m_drag == Drag::SatVal) {
        m_s = qBound(0.0,
                     qreal(pos.x() - m_svRect.left()) / (m_svRect.width() - 1),
                     1.0);
        m_v = 1.0 - qBound(0.0,
                           qreal(pos.y() - m_svRect.top()) /
                             (m_svRect.height() - 1),
                           1.0);
        applyHsv();
    } else if (m_drag == Drag::Hue) {
        m_h = qBound(0.0,
                     qreal(pos.x() - m_hueRect.left()) / m_hueRect.width(),
                     0.9999);
        applyHsv();
    }
}

void HexColorPicker::mousePressEvent(QMouseEvent* e)
{
    e->accept();
    if (e->button() != Qt::LeftButton) {
        return;
    }
    const QPoint pos = e->pos();
    if (m_svRect.adjusted(-4, -4, 4, 4).contains(pos)) {
        m_drag = Drag::SatVal;
        updateFromPoint(pos);
    } else if (m_hueRect.adjusted(-2, -6, 2, 6).contains(pos)) {
        m_drag = Drag::Hue;
        updateFromPoint(pos);
    } else if (m_eyeRect.contains(pos)) {
        emit eyedropperRequested();
    } else {
        for (int i = 0; i < m_recentRects.size(); ++i) {
            if (m_recentRects[i].contains(pos)) {
                setColor(m_recent[i]);
                emit colorChanged(m_color);
                emit accepted(m_color);
                return;
            }
        }
    }
}

void HexColorPicker::mouseMoveEvent(QMouseEvent* e)
{
    e->accept();
    if (m_drag != Drag::None) {
        updateFromPoint(e->pos());
    }
}

void HexColorPicker::mouseReleaseEvent(QMouseEvent* e)
{
    e->accept();
    m_drag = Drag::None;
}

void HexColorPicker::keyPressEvent(QKeyEvent* e)
{
    if (e->key() == Qt::Key_Return || e->key() == Qt::Key_Enter) {
        emit accepted(m_color);
        return;
    }
    QWidget::keyPressEvent(e);
}
