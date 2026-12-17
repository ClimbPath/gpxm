import 'exceptions.dart';
import 'options.dart';

const Set<String> _gpxNamespaces = {
  'http://www.topografix.com/GPX/1/1',
  'http://www.topografix.com/GPX/1/0',
};

const Set<String> _trackPointExtNamespaces = {
  'http://www.garmin.com/xmlschemas/TrackPointExtension/v1',
  'http://www.garmin.com/xmlschemas/TrackPointExtension/v2',
};

const String _garminPowerNamespace =
    'http://www.garmin.com/xmlschemas/PowerExtension/v1';
const String _garminVendorNamespace =
    'http://www.garmin.com/xmlschemas/GpxExtensions/v3';
const String _cluetrustNamespace =
    'http://www.cluetrust.com/XML/GPXDATA/1/0';

const Set<String> _sensorTpxNames = {'depth', 'speed', 'course', 'bearing'};
const Set<String> _sensorCluetrustNames = {
  'distance',
  'speed',
  'seaLevelPressure',
};

final class _XmlNode {
  final String raw;

  _XmlNode(this.raw);

  String serialize() => raw;
}

final class _XmlElement extends _XmlNode {
  final String qualifiedName;
  final String prefix;
  final String localName;
  final String namespaceUri;
  final String rawAttributes;
  final bool selfClosing;
  final List<_XmlNode> children = [];
  _XmlElement? parent;

  _XmlElement({
    required this.qualifiedName,
    required this.prefix,
    required this.localName,
    required this.namespaceUri,
    required this.rawAttributes,
    required this.selfClosing,
    required this.parent,
  }) : super('');

  @override
  String serialize() {
    if (selfClosing && children.isEmpty) {
      return '<$qualifiedName$rawAttributes/>';
    }
    final buffer = StringBuffer()
      ..write('<')
      ..write(qualifiedName)
      ..write(rawAttributes)
      ..write('>');
    for (final child in children) {
      buffer.write(child.serialize());
    }
    buffer
      ..write('</')
      ..write(qualifiedName)
      ..write('>');
    return buffer.toString();
  }
}

final class Cleaner {
  const Cleaner();

  String clean(String gpxData, GpxmOptions options) {
    if (!options.shouldClean) {
      return gpxData;
    }

    final rootNodes = _parseXml(gpxData);
    final elements = <_XmlElement>[];
    for (final node in rootNodes) {
      if (node is _XmlElement) {
        elements.add(node);
      }
    }
    if (elements.length != 1) {
      throw const InvalidFormatException(
        'Failed to parse GPX XML for cleaning.',
      );
    }

    final extensions = <_XmlElement>[];
    _collectExtensions(elements.first, extensions);

    for (final extension in extensions) {
      final parent = extension.parent;
      if (parent == null) {
        continue;
      }

      if (options.stripExtensions) {
        parent.children.remove(extension);
        extension.parent = null;
        continue;
      }

      _cleanExtensionNode(extension, options);
      if (!_hasMeaningfulContent(extension)) {
        parent.children.remove(extension);
        extension.parent = null;
      }
    }

    final output = StringBuffer();
    for (final node in rootNodes) {
      output.write(node.serialize());
    }
    return output.toString();
  }

  void _collectExtensions(_XmlElement element, List<_XmlElement> result) {
    if (_isExtensionsElement(element)) {
      result.add(element);
    }
    for (final child in element.children) {
      if (child is _XmlElement) {
        _collectExtensions(child, result);
      }
    }
  }

  void _cleanExtensionNode(_XmlElement container, GpxmOptions options) {
    final childElements = container.children.whereType<_XmlElement>().toList();

    for (final child in childElements) {
      if (_shouldRemoveElement(child, options)) {
        container.children.remove(child);
        child.parent = null;
        continue;
      }

      _cleanExtensionNode(child, options);

      if (_isWrapperExtension(child) && !_hasMeaningfulContent(child)) {
        container.children.remove(child);
        child.parent = null;
      }
    }
  }

  bool _shouldRemoveElement(_XmlElement element, GpxmOptions options) {
    final ns = element.namespaceUri;
    final name = element.localName;

    if (options.removeVendorMetadata && ns == _garminVendorNamespace) {
      return true;
    }

    if (options.removeHeartRate) {
      if (_trackPointExtNamespaces.contains(ns) && name == 'hr') {
        return true;
      }
      if (ns == _cluetrustNamespace && name == 'hr') {
        return true;
      }
    }

    if (options.removeCadence) {
      if (_trackPointExtNamespaces.contains(ns) && name == 'cad') {
        return true;
      }
      if (ns == _cluetrustNamespace && name == 'cadence') {
        return true;
      }
    }

    if (options.removePower) {
      if (ns == _garminPowerNamespace && name == 'PowerInWatts') {
        return true;
      }
      if (_isDirectPowerElement(element)) {
        return true;
      }
    }

    if (options.removeTemperature) {
      if (_trackPointExtNamespaces.contains(ns) &&
          (name == 'atemp' || name == 'wtemp')) {
        return true;
      }
      if (ns == _cluetrustNamespace && name == 'temp') {
        return true;
      }
    }

    if (options.removeSensors) {
      if (_trackPointExtNamespaces.contains(ns) &&
          _sensorTpxNames.contains(name)) {
        return true;
      }
      if (ns == _cluetrustNamespace && _sensorCluetrustNames.contains(name)) {
        return true;
      }
    }

    return false;
  }

  bool _isExtensionsElement(_XmlElement element) {
    if (element.localName != 'extensions') {
      return false;
    }
    return element.namespaceUri.isEmpty ||
        _gpxNamespaces.contains(element.namespaceUri);
  }

  bool _isWrapperExtension(_XmlElement element) {
    return _trackPointExtNamespaces.contains(element.namespaceUri) &&
        element.localName == 'TrackPointExtension';
  }

  bool _isDirectPowerElement(_XmlElement element) {
    if (element.localName != 'power') {
      return false;
    }
    if (element.namespaceUri.isNotEmpty &&
        !_gpxNamespaces.contains(element.namespaceUri)) {
      return false;
    }
    final parent = element.parent;
    return parent != null && _isExtensionsElement(parent);
  }

  bool _hasMeaningfulContent(_XmlElement element) {
    for (final child in element.children) {
      if (child is _XmlElement) {
        return true;
      }
      if (child.raw.trim().isNotEmpty) {
        return true;
      }
    }
    return false;
  }

  List<_XmlNode> _parseXml(String xml) {
    final rootNodes = <_XmlNode>[];
    final stack = <_XmlElement>[];
    final nsStack = <Map<String, String>>[{}];

    void addNode(_XmlNode node) {
      if (stack.isEmpty) {
        rootNodes.add(node);
      } else {
        stack.last.children.add(node);
      }
    }

    var index = 0;
    final length = xml.length;

    while (index < length) {
      final tagStart = xml.indexOf('<', index);
      if (tagStart == -1) {
        final text = xml.substring(index);
        if (text.isNotEmpty) {
          addNode(_XmlNode(text));
        }
        break;
      }

      if (tagStart > index) {
        addNode(_XmlNode(xml.substring(index, tagStart)));
      }

      if (xml.startsWith('<!--', tagStart)) {
        final end = xml.indexOf('-->', tagStart + 4);
        if (end == -1) {
          throw const InvalidFormatException(
            'Failed to parse GPX XML for cleaning.',
          );
        }
        addNode(_XmlNode(xml.substring(tagStart, end + 3)));
        index = end + 3;
        continue;
      }

      if (xml.startsWith('<![CDATA[', tagStart)) {
        final end = xml.indexOf(']]>', tagStart + 9);
        if (end == -1) {
          throw const InvalidFormatException(
            'Failed to parse GPX XML for cleaning.',
          );
        }
        addNode(_XmlNode(xml.substring(tagStart, end + 3)));
        index = end + 3;
        continue;
      }

      if (xml.startsWith('<?', tagStart)) {
        final end = xml.indexOf('?>', tagStart + 2);
        if (end == -1) {
          throw const InvalidFormatException(
            'Failed to parse GPX XML for cleaning.',
          );
        }
        addNode(_XmlNode(xml.substring(tagStart, end + 2)));
        index = end + 2;
        continue;
      }

      if (xml.startsWith('<!', tagStart)) {
        final end = xml.indexOf('>', tagStart + 2);
        if (end == -1) {
          throw const InvalidFormatException(
            'Failed to parse GPX XML for cleaning.',
          );
        }
        addNode(_XmlNode(xml.substring(tagStart, end + 1)));
        index = end + 1;
        continue;
      }

      final tagEnd = _findTagEnd(xml, tagStart + 1);
      if (tagEnd == -1) {
        throw const InvalidFormatException(
          'Failed to parse GPX XML for cleaning.',
        );
      }

      final inside = xml.substring(tagStart + 1, tagEnd);
      if (inside.isEmpty) {
        throw const InvalidFormatException(
          'Failed to parse GPX XML for cleaning.',
        );
      }

      if (inside.startsWith('/')) {
        final closingName = inside.substring(1).trim();
        if (stack.isEmpty || stack.last.qualifiedName != closingName) {
          throw const InvalidFormatException(
            'Failed to parse GPX XML for cleaning.',
          );
        }
        stack.removeLast();
        nsStack.removeLast();
        index = tagEnd + 1;
        continue;
      }

      var content = inside;
      var selfClosing = false;
      final trimmedRight = content.trimRight();
      if (trimmedRight.endsWith('/')) {
        selfClosing = true;
        content = trimmedRight.substring(0, trimmedRight.length - 1);
      }

      var nameEnd = 0;
      while (nameEnd < content.length && !_isWhitespace(content.codeUnitAt(nameEnd))) {
        nameEnd++;
      }

      final qualifiedName = content.substring(0, nameEnd);
      if (qualifiedName.isEmpty) {
        throw const InvalidFormatException(
          'Failed to parse GPX XML for cleaning.',
        );
      }

      final rawAttributes = content.substring(nameEnd);
      final currentNs = Map<String, String>.from(nsStack.last);
      _extractNamespaces(rawAttributes, currentNs);

      final colonIndex = qualifiedName.indexOf(':');
      final prefix = colonIndex == -1 ? '' : qualifiedName.substring(0, colonIndex);
      final localName =
          colonIndex == -1 ? qualifiedName : qualifiedName.substring(colonIndex + 1);
      final namespaceUri = currentNs[prefix] ?? '';

      final element = _XmlElement(
        qualifiedName: qualifiedName,
        prefix: prefix,
        localName: localName,
        namespaceUri: namespaceUri,
        rawAttributes: rawAttributes,
        selfClosing: selfClosing,
        parent: stack.isEmpty ? null : stack.last,
      );

      addNode(element);

      if (!selfClosing) {
        stack.add(element);
        nsStack.add(currentNs);
      }

      index = tagEnd + 1;
    }

    if (stack.isNotEmpty) {
      throw const InvalidFormatException(
        'Failed to parse GPX XML for cleaning.',
      );
    }

    return rootNodes;
  }

  int _findTagEnd(String xml, int start) {
    var quote = 0;
    for (var i = start; i < xml.length; i++) {
      final code = xml.codeUnitAt(i);
      if (quote != 0) {
        if (code == quote) {
          quote = 0;
        }
      } else if (code == 34 || code == 39) {
        quote = code;
      } else if (code == 62) {
        return i;
      }
    }
    return -1;
  }

  void _extractNamespaces(String rawAttributes, Map<String, String> target) {
    final pattern = RegExp(
      r'''xmlns(?::([A-Za-z0-9_.\-]+))?\s*=\s*(?:"([^"]*)"|'([^']*)')''',
    );
    for (final match in pattern.allMatches(rawAttributes)) {
      final prefix = match.group(1) ?? '';
      final uri = match.group(2) ?? match.group(3) ?? '';
      target[prefix] = uri;
    }
  }

  bool _isWhitespace(int code) =>
      code == 32 || code == 9 || code == 10 || code == 13;
}