// SPDX-License-Identifier: GPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Harith Dilshan (h4rithd)

#pragma once

#include <QColor>
#include <QVector>
#include <QWidget>

class QLineEdit;

// The custom-colour popup: a saturation/brightness square, a hue bar, a hex
// field (#RRGGBB), an eyedropper and the recently used colours.
class HexColorPicker : public QWidget
{
    Q_OBJECT
public:
    explicit HexColorPicker(QWidget* parent = nullptr);

    void setColor(const QColor& color);
    QColor color() const { return m_color; }
    void setRecent(const QVector<QColor>& recent);
    // Show the popup next to (above, if there is room) the given rect.
    void popupNear(const QRect& anchor);
    void focusHex();

signals:
    // Sent on every change, so the drawing colour follows live.
    void colorChanged(const QColor& color);
    // Enter in the hex field, a click on a recent colour, or closing.
    void accepted(const QColor& color);
    void eyedropperRequested();

protected:
    void paintEvent(QPaintEvent* event) override;
    void mousePressEvent(QMouseEvent* event) override;
    void mouseMoveEvent(QMouseEvent* event) override;
    void mouseReleaseEvent(QMouseEvent* event) override;
    void keyPressEvent(QKeyEvent* event) override;

private:
    enum class Drag
    {
        None,
        SatVal,
        Hue
    };

    void updateFromPoint(const QPoint& p);
    void applyHsv();
    void syncHexField();
    void buildSatValImage();

    QRect m_svRect, m_hueRect, m_previewRect, m_eyeRect;
    QVector<QRect> m_recentRects;
    QVector<QColor> m_recent;
    QImage m_svImage;
    QLineEdit* m_hex;
    QColor m_color;
    float m_h = 0, m_s = 1, m_v = 1;
    int m_svImageHue = -1;
    Drag m_drag = Drag::None;
};
