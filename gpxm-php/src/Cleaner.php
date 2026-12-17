<?php

declare(strict_types=1);

namespace GPXM;

use DOMDocument;
use DOMElement;
use DOMNode;
use GPXM\Exceptions\InvalidFormatException;

final class Cleaner
{
    private const GPX_NAMESPACES = [
        'http://www.topografix.com/GPX/1/1',
        'http://www.topografix.com/GPX/1/0',
    ];

    private const TRACK_POINT_EXT_NAMESPACES = [
        'http://www.garmin.com/xmlschemas/TrackPointExtension/v1',
        'http://www.garmin.com/xmlschemas/TrackPointExtension/v2',
    ];

    private const GARMIN_POWER_NAMESPACE = 'http://www.garmin.com/xmlschemas/PowerExtension/v1';
    private const GARMIN_VENDOR_NAMESPACE = 'http://www.garmin.com/xmlschemas/GpxExtensions/v3';
    private const CLUETRUST_NAMESPACE = 'http://www.cluetrust.com/XML/GPXDATA/1/0';

    public function clean(string $gpxData, Options $options): string
    {
        if (!$options->shouldClean()) {
            return $gpxData;
        }

        $previousErrors = libxml_use_internal_errors(true);
        $document = new DOMDocument();
        $document->preserveWhiteSpace = true;
        $document->formatOutput = false;

        try {
            $loaded = $document->loadXML($gpxData, LIBXML_NONET);
            if ($loaded === false || $document->documentElement === null) {
                throw new InvalidFormatException('Failed to parse GPX XML for cleaning.');
            }
        } finally {
            libxml_clear_errors();
            libxml_use_internal_errors($previousErrors);
        }

        $extensions = [];
        foreach ($document->getElementsByTagName('*') as $element) {
            if ($this->isExtensionsElement($element)) {
                $extensions[] = $element;
            }
        }

        foreach ($extensions as $extension) {
            if ($options->stripExtensions) {
                $extension->parentNode?->removeChild($extension);
                continue;
            }

            $this->cleanExtensionNode($extension, $options);
            if (!$this->hasMeaningfulContent($extension)) {
                $extension->parentNode?->removeChild($extension);
            }
        }

        $result = $document->saveXML();
        if ($result === false) {
            throw new InvalidFormatException('Failed to serialize cleaned GPX XML.');
        }

        return $result;
    }

    private function cleanExtensionNode(DOMElement $container, Options $options): void
    {
        $children = [];
        foreach ($container->childNodes as $child) {
            if ($child instanceof DOMElement) {
                $children[] = $child;
            }
        }

        foreach ($children as $child) {
            if ($this->shouldRemoveElement($child, $options)) {
                $container->removeChild($child);
                continue;
            }

            $this->cleanExtensionNode($child, $options);

            if ($this->isWrapperExtension($child) && !$this->hasMeaningfulContent($child)) {
                $container->removeChild($child);
            }
        }
    }

    private function shouldRemoveElement(DOMElement $element, Options $options): bool
    {
        $ns = $element->namespaceURI ?? '';
        $name = $element->localName ?? $element->nodeName;

        if ($options->removeVendorMetadata && $ns === self::GARMIN_VENDOR_NAMESPACE) {
            return true;
        }

        if ($options->removeHeartRate) {
            if (in_array($ns, self::TRACK_POINT_EXT_NAMESPACES, true) && $name === 'hr') {
                return true;
            }
            if ($ns === self::CLUETRUST_NAMESPACE && $name === 'hr') {
                return true;
            }
        }

        if ($options->removeCadence) {
            if (in_array($ns, self::TRACK_POINT_EXT_NAMESPACES, true) && $name === 'cad') {
                return true;
            }
            if ($ns === self::CLUETRUST_NAMESPACE && $name === 'cadence') {
                return true;
            }
        }

        if ($options->removePower) {
            if ($ns === self::GARMIN_POWER_NAMESPACE && $name === 'PowerInWatts') {
                return true;
            }
            if ($this->isDirectPowerElement($element)) {
                return true;
            }
        }

        if ($options->removeTemperature) {
            if (in_array($ns, self::TRACK_POINT_EXT_NAMESPACES, true) && ($name === 'atemp' || $name === 'wtemp')) {
                return true;
            }
            if ($ns === self::CLUETRUST_NAMESPACE && $name === 'temp') {
                return true;
            }
        }

        if ($options->removeSensors) {
            if (in_array($ns, self::TRACK_POINT_EXT_NAMESPACES, true) && in_array($name, ['depth', 'speed', 'course', 'bearing'], true)) {
                return true;
            }
            if ($ns === self::CLUETRUST_NAMESPACE && in_array($name, ['distance', 'speed', 'seaLevelPressure'], true)) {
                return true;
            }
        }

        return false;
    }

    private function isExtensionsElement(DOMElement $element): bool
    {
        if (($element->localName ?? '') !== 'extensions') {
            return false;
        }

        $ns = $element->namespaceURI ?? '';
        return $ns === '' || in_array($ns, self::GPX_NAMESPACES, true);
    }

    private function isWrapperExtension(DOMElement $element): bool
    {
        $ns = $element->namespaceURI ?? '';
        $name = $element->localName ?? '';

        return in_array($ns, self::TRACK_POINT_EXT_NAMESPACES, true) && $name === 'TrackPointExtension';
    }

    private function isDirectPowerElement(DOMElement $element): bool
    {
        $ns = $element->namespaceURI ?? '';
        $name = $element->localName ?? '';

        if ($name !== 'power') {
            return false;
        }

        if ($ns !== '' && !in_array($ns, self::GPX_NAMESPACES, true)) {
            return false;
        }

        $parent = $element->parentNode;
        return $parent instanceof DOMElement && $this->isExtensionsElement($parent);
    }

    private function hasMeaningfulContent(DOMNode $node): bool
    {
        foreach ($node->childNodes as $child) {
            if ($child instanceof DOMElement) {
                return true;
            }
            if ($child->nodeType === XML_TEXT_NODE && trim((string) $child->nodeValue) !== '') {
                return true;
            }
        }

        return false;
    }
}