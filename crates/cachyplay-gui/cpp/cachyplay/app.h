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

// For the window check: move the mouse to a point of the window and press there (down), or let go
// outside every button (not down). Goes the same way as a real click, so whatever covers a button
// takes the press here too.
void pressAt(double x, double y, bool down);

// Qt's warnings since the last call (QML errors, binding loops, images that didn't load), one per
// line, for CachyPlay's log. They still go to the terminal as before. Safe from any thread.
QString takeWindowWarnings();
