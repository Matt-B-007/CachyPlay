// SPDX-License-Identifier: GPL-3.0-or-later
// Starting the Qt application and the QML window (Qt's own classes, called from Rust).
#pragma once
#include <QtCore/QString>

// Opens the window and runs until it closes; returns the exit code (3: the window didn't load).
int runWindow();

// "dark" or "light": Breeze Dark or Breeze Light for this window; anything else follows the desktop.
void applyColorScheme(const QString &which);

// Whether a file is built into the program (":/qt/qml/CachyPlay/Main.qml").
bool resourceExists(const QString &path);
