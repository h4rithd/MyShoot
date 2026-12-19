// SPDX-License-Identifier: GPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 MyShoot contributors

#include "configwindow.h"
#include "utils/confighandler.h"
#include "utils/globalvalues.h"
#include "utils/screenshotsaver.h"
#include "core/controller.h"

#include <QCheckBox>
#include <QDir>
#include <QFileDialog>
#include <QPushButton>
#include <QFrame>
#include <QHBoxLayout>
#include <QIcon>
#include <QKeyEvent>
#include <QKeySequence>
#include <QLabel>
#include <QPixmap>
#include <QVBoxLayout>

namespace {
QLabel* sectionTitle(const QString& text, QWidget* parent)
{
    auto* label = new QLabel(text.toUpper(), parent);
    label->setObjectName(QStringLiteral("section"));
    return label;
}
} // namespace

ConfigWindow::ConfigWindow(QWidget* parent)
  : QWidget(parent)
{
    setAttribute(Qt::WA_DeleteOnClose);
    setWindowTitle(tr("MyShoot Settings"));
    setWindowIcon(QIcon(GlobalValues::iconPath()));
    setMinimumWidth(460);

    setStyleSheet(QStringLiteral(
      "ConfigWindow { background: #15161A; }"
      "QLabel { color: #E8E9EE; }"
      "QLabel#title { font-size: 20pt; font-weight: 600; }"
      "QLabel#muted, QLabel#subtitle { color: #8B8F9A; }"
      "QLabel#section { color: #7F8BFF; font-size: 9pt; font-weight: 600;"
      " letter-spacing: 1px; }"
      "QFrame#card { background: #1E2026; border: 1px solid #2A2D35;"
      " border-radius: 12px; }"
      "QLabel#kbd { background: #2A2D35; border: 1px solid #3A3E48;"
      " border-radius: 6px; padding: 4px 10px; font-weight: 600; }"
      "QCheckBox { color: #E8E9EE; spacing: 10px; }"
      "QCheckBox::indicator { width: 34px; height: 20px; border-radius: 10px;"
      " background: #3A3E48; }"
      "QCheckBox::indicator:checked { background: #3D7EFF; }"
      "QPushButton { background: #2A2D35; color: #E8E9EE; border: 1px solid"
      " #3A3E48; border-radius: 6px; padding: 5px 12px; }"
      "QPushButton:hover { background: #33363F; }"));

    auto* root = new QVBoxLayout(this);
    root->setContentsMargins(24, 24, 24, 24);
    root->setSpacing(16);

    // Header
    auto* header = new QHBoxLayout();
    auto* logo = new QLabel(this);
    logo->setPixmap(QIcon(GlobalValues::iconPath()).pixmap(56, 56));
    auto* titles = new QVBoxLayout();
    auto* title = new QLabel(QStringLiteral("MyShoot"), this);
    title->setObjectName(QStringLiteral("title"));
    auto* version = new QLabel(
      tr("Version %1  ·  offline").arg(APP_VERSION), this);
    version->setObjectName(QStringLiteral("muted"));
    titles->addWidget(title);
    titles->addWidget(version);
    header->addWidget(logo);
    header->addSpacing(8);
    header->addLayout(titles);
    header->addStretch();
    root->addLayout(header);

    // Shortcut card
    root->addWidget(sectionTitle(tr("Capture"), this));
    auto* shortcutCard = new QFrame(this);
    shortcutCard->setObjectName(QStringLiteral("card"));
    auto* sc = new QHBoxLayout(shortcutCard);
    sc->setContentsMargins(16, 12, 16, 12);
    auto* scText = new QLabel(tr("Take a screenshot"), shortcutCard);
    auto* kbd = new QLabel(
      QKeySequence(ConfigHandler().shortcut("TAKE_SCREENSHOT"))
        .toString(QKeySequence::NativeText),
      shortcutCard);
    kbd->setObjectName(QStringLiteral("kbd"));
    sc->addWidget(scText);
    sc->addStretch();
    sc->addWidget(kbd);
    root->addWidget(shortcutCard);

    auto* howto = new QLabel(
      tr("Drag to select and annotate. Enter or Ctrl+C copies, Ctrl+S also "
         "saves a PNG, Ctrl+P pins it on screen. Keys 1 to 6 pick a colour, "
         "7 opens the custom colour picker."),
      this);
    howto->setObjectName(QStringLiteral("muted"));
    howto->setWordWrap(true);
    root->addWidget(howto);

    // Behaviour
    root->addWidget(sectionTitle(tr("Behaviour"), this));
    auto* card = new QFrame(this);
    card->setObjectName(QStringLiteral("card"));
    auto* cl = new QVBoxLayout(card);
    cl->setContentsMargins(16, 12, 16, 12);
    cl->setSpacing(12);

    ConfigHandler config;
    auto* startup = addToggle(cl,
                              tr("Launch at login"),
                              tr("Keep MyShoot ready in the background."),
                              config.startupLaunch());
    connect(startup, &QCheckBox::toggled, this, [](bool on) {
        ConfigHandler().setStartupLaunch(on);
    });

    auto* help = addToggle(cl,
                           tr("Show shortcut hints"),
                           tr("Display the key help when a capture starts."),
                           config.showHelp());
    connect(help, &QCheckBox::toggled, this, [](bool on) {
        ConfigHandler().setShowHelp(on);
    });

    auto* magnifier = addToggle(cl,
                                tr("Magnifier"),
                                tr("Show a zoomed view around the cursor."),
                                config.showMagnifier());
    connect(magnifier, &QCheckBox::toggled, this, [](bool on) {
        ConfigHandler().setShowMagnifier(on);
    });

    auto* notify = addToggle(cl,
                             tr("Notifications"),
                             tr("Confirm when an image is saved."),
                             config.showDesktopNotification());
    connect(notify, &QCheckBox::toggled, this, [](bool on) {
        ConfigHandler().setShowDesktopNotification(on);
    });

    auto* activeMonitor =
      addToggle(cl,
                tr("Skip monitor picker"),
                tr("Always capture the monitor under the cursor."),
                config.captureActiveMonitor());
    connect(activeMonitor, &QCheckBox::toggled, this, [](bool on) {
        ConfigHandler().setCaptureActiveMonitor(on);
    });
    root->addWidget(card);

    // Saving
    root->addWidget(sectionTitle(tr("Saving"), this));
    auto* saveCard = new QFrame(this);
    saveCard->setObjectName(QStringLiteral("card"));
    auto* sl = new QHBoxLayout(saveCard);
    sl->setContentsMargins(16, 12, 16, 12);
    auto* folderTexts = new QVBoxLayout();
    folderTexts->setSpacing(2);
    folderTexts->addWidget(new QLabel(tr("Save folder"), saveCard));
    auto* folder =
      new QLabel(QDir::toNativeSeparators(screenshotFolder()), saveCard);
    folder->setObjectName(QStringLiteral("subtitle"));
    folder->setTextInteractionFlags(Qt::TextSelectableByMouse);
    folderTexts->addWidget(folder);
    auto* change = new QPushButton(tr("Change..."), saveCard);
    auto* open = new QPushButton(tr("Open"), saveCard);
    connect(change, &QPushButton::clicked, this, [this, folder]() {
        const QString dir = QFileDialog::getExistingDirectory(
          this, tr("Save screenshots to"), screenshotFolder());
        if (!dir.isEmpty()) {
            ConfigHandler().setSavePath(QDir::cleanPath(dir));
            folder->setText(QDir::toNativeSeparators(screenshotFolder()));
        }
    });
    connect(open, &QPushButton::clicked, this, []() {
        Controller::instance()->openScreenshotFolder();
    });
    sl->addLayout(folderTexts, 1);
    sl->addWidget(change);
    sl->addWidget(open);
    root->addWidget(saveCard);

    // About / credits
    root->addWidget(sectionTitle(tr("About"), this));
    auto* developer = new QLabel(
      tr("Developed by <b>Harith Dilshan</b> aka <b>h4rithd</b>"), this);
    root->addWidget(developer);

    auto* about = new QLabel(
      tr("MyShoot is a personal, stripped-down redesign of <b>Flameshot</b>. "
         "All screenshot engine credit goes to the Flameshot authors and "
         "contributors (github.com/flameshot-org/flameshot). Licensed under "
         "the GNU GPL v3."),
      this);
    about->setObjectName(QStringLiteral("muted"));
    about->setWordWrap(true);
    about->setTextInteractionFlags(Qt::TextSelectableByMouse);
    root->addWidget(about);
    root->addStretch();
}

QCheckBox* ConfigWindow::addToggle(QVBoxLayout* layout,
                                   const QString& title,
                                   const QString& subtitle,
                                   bool checked)
{
    auto* row = new QHBoxLayout();
    auto* texts = new QVBoxLayout();
    texts->setSpacing(2);
    auto* t = new QLabel(title, this);
    auto* s = new QLabel(subtitle, this);
    s->setObjectName(QStringLiteral("subtitle"));
    texts->addWidget(t);
    texts->addWidget(s);
    auto* box = new QCheckBox(this);
    box->setChecked(checked);
    row->addLayout(texts);
    row->addStretch();
    row->addWidget(box);
    layout->addLayout(row);
    return box;
}

void ConfigWindow::keyPressEvent(QKeyEvent* e)
{
    if (e->key() == Qt::Key_Escape) {
        close();
    }
}
