// SPDX-License-Identifier: GPL-3.0-or-later
// SPDX-FileCopyrightText: 2017-2019 Alejandro Sirgo Rica & Contributors
// SPDX-FileCopyrightText: 2026 MyShoot contributors

#include "buttonhandler.h"
#include "utils/globalvalues.h"

#include <QGraphicsDropShadowEffect>
#include <QPainter>
#include <QWidget>

namespace {

constexpr int kPadding = 6;  // inner padding of the dock
constexpr int kSpacing = 4;  // gap between buttons
constexpr int kGap = 10;     // distance between selection and dock
constexpr int kSepWidth = 9; // separator slot between groups

// Rounded, translucent dark bar drawn behind the buttons.
class DockBackground : public QWidget
{
public:
    explicit DockBackground(QWidget* parent)
      : QWidget(parent)
    {
        setAttribute(Qt::WA_TransparentForMouseEvents, false);
        auto* shadow = new QGraphicsDropShadowEffect(this);
        shadow->setBlurRadius(28);
        shadow->setOffset(0, 6);
        shadow->setColor(QColor(0, 0, 0, 150));
        setGraphicsEffect(shadow);
    }

protected:
    void paintEvent(QPaintEvent*) override
    {
        QPainter p(this);
        p.setRenderHint(QPainter::Antialiasing);
        const QRectF r = QRectF(rect()).adjusted(0.5, 0.5, -0.5, -0.5);
        p.setPen(QPen(QColor(255, 255, 255, 26), 1.0));
        p.setBrush(QColor(24, 25, 30, 238));
        const qreal radius = qMin<qreal>(14.0, r.height() / 2.0);
        p.drawRoundedRect(r, radius, radius);
    }
};

class DockSeparator : public QWidget
{
public:
    explicit DockSeparator(QWidget* parent)
      : QWidget(parent)
    {
        setAttribute(Qt::WA_TransparentForMouseEvents);
    }

protected:
    void paintEvent(QPaintEvent*) override
    {
        QPainter p(this);
        p.setPen(QPen(QColor(255, 255, 255, 40), 1.0));
        const int x = width() / 2;
        p.drawLine(x, height() / 5, x, height() * 4 / 5);
    }
};

} // namespace

ButtonHandler::ButtonHandler(QObject* parent)
  : QObject(parent)
  , m_buttonsAreInside(false)
  , m_visible(false)
{
    if (auto* host = qobject_cast<QWidget*>(parent)) {
        m_background = new DockBackground(host);
        m_background->hide();
    }
}

void ButtonHandler::setGroups(const QVector<QVector<QWidget*>>& groups)
{
    m_groups.clear();
    for (const auto& g : groups) {
        if (!g.isEmpty()) {
            m_groups << g;
        }
    }
    auto* host = qobject_cast<QWidget*>(parent());
    while (host && m_separators.size() < m_groups.size() - 1) {
        auto* sep = new DockSeparator(host);
        sep->hide();
        m_separators << sep;
    }
}

size_t ButtonHandler::size() const
{
    size_t n = 0;
    for (const auto& g : m_groups) {
        n += g.size();
    }
    return n;
}

bool ButtonHandler::isVisible() const
{
    return m_visible;
}

bool ButtonHandler::buttonsAreInside() const
{
    return m_buttonsAreInside;
}

bool ButtonHandler::contains(const QPoint& p) const
{
    return m_visible && m_dockRect.contains(p);
}

void ButtonHandler::updateScreenRegions(const QVector<QRect>& rects)
{
    m_screenRegions = rects;
}

void ButtonHandler::updateScreenRegions(const QRect& rect)
{
    m_screenRegions = { rect };
}

QSize ButtonHandler::dockSize() const
{
    const int b = GlobalValues::buttonBaseSize();
    const int items = static_cast<int>(size());
    int width = 2 * kPadding + items * b + qMax(0, items - 1) * kSpacing;
    width += qMax(0, static_cast<int>(m_groups.size()) - 1) * kSepWidth;
    return { width, b + 2 * kPadding };
}

QRect ButtonHandler::regionFor(const QRect& selection) const
{
    for (const QRect& r : m_screenRegions) {
        if (r.intersects(selection) || r.contains(selection.center())) {
            return r;
        }
    }
    return m_screenRegions.isEmpty() ? QRect() : m_screenRegions.first();
}

void ButtonHandler::updatePosition(const QRect& selection)
{
    if (m_groups.isEmpty()) {
        return;
    }
    const QRect region = regionFor(selection);
    const QSize size = dockSize();

    // Preferred: centred under the selection. Then above. Then inside.
    int x = selection.center().x() - size.width() / 2;
    int y = selection.bottom() + kGap;
    m_buttonsAreInside = false;
    if (!region.isNull() && y + size.height() > region.bottom()) {
        y = selection.top() - kGap - size.height();
        if (y < region.top()) {
            y = selection.bottom() - kGap - size.height();
            m_buttonsAreInside = true;
        }
    }
    if (!region.isNull()) {
        x = qBound(region.left() + kGap,
                   x,
                   qMax(region.left() + kGap,
                        region.right() - kGap - size.width()));
        y = qBound(region.top(), y, region.bottom() - size.height());
    }

    m_dockRect = QRect(QPoint(x, y), size);
    if (m_background) {
        m_background->setGeometry(m_dockRect);
    }

    const int b = GlobalValues::buttonBaseSize();
    int cx = x + kPadding;
    const int cy = y + kPadding;
    for (int g = 0; g < m_groups.size(); ++g) {
        if (g > 0) {
            m_separators[g - 1]->setGeometry(cx - kSpacing, cy, kSepWidth, b);
            cx += kSepWidth;
        }
        for (QWidget* w : m_groups[g]) {
            w->resize(b, b);
            w->move(cx, cy);
            cx += b + kSpacing;
        }
    }
}

void ButtonHandler::hide()
{
    m_visible = false;
    if (m_background) {
        m_background->hide();
    }
    for (QWidget* sep : m_separators) {
        sep->hide();
    }
    for (const auto& g : m_groups) {
        for (QWidget* w : g) {
            w->hide();
        }
    }
}

void ButtonHandler::show()
{
    if (m_visible) {
        return;
    }
    m_visible = true;
    if (m_background) {
        m_background->show();
        m_background->raise();
    }
    for (QWidget* sep : m_separators) {
        sep->show();
        sep->raise();
    }
    for (const auto& g : m_groups) {
        for (QWidget* w : g) {
            w->show();
            w->raise();
        }
    }
}
