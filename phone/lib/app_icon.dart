/// Settings' App icon: the new drawing (the default) or the classic winged picture, on the home screen and in the app.
///
/// Android keeps the choice itself, as which of the two launcher entries (MainActivity.kt) is switched on.
library;

import 'package:flutter/material.dart';
import 'package:flutter/services.dart';

/// Whether the mark is the classic picture; the marks on screen follow it.
final markClassic = ValueNotifier(false);

const _channel = MethodChannel('noctorium/app-icon');

/// Reads the home screen's icon, once at the start.
Future<void> loadAppIcon() async {
  try {
    markClassic.value = await _channel.invokeMethod<bool>('get') ?? false;
  } catch (_) {
    // Not on Android (the tests): the new icon.
  }
}

Future<void> setAppIcon(bool classic) async {
  markClassic.value = classic;
  try {
    await _channel.invokeMethod('set', {'classic': classic});
  } catch (_) {}
}

/// New or Classic, with a line on what changes.
class AppIconPicker extends StatelessWidget {
  const AppIconPicker({super.key});

  @override
  Widget build(BuildContext context) => ValueListenableBuilder(
        valueListenable: markClassic,
        builder: (context, classic, _) => Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            SegmentedButton<bool>(
              segments: const [
                ButtonSegment(value: false, label: Text('New')),
                ButtonSegment(value: true, label: Text('Classic'))
              ],
              selected: {classic},
              onSelectionChanged: (v) => setAppIcon(v.first),
            ),
            const SizedBox(height: 6),
            Text(
              'The new purple drawing, or the classic winged one. The home screen takes a moment to change.',
              style: Theme.of(context).textTheme.bodySmall,
            ),
          ],
        ),
      );
}
