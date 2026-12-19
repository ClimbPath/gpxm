<?php

declare(strict_types=1);

namespace Gpxm;

final class Options
{
    public bool $clean;
    public bool $stripExtensions;
    public bool $removeHeartRate;
    public bool $removeCadence;
    public bool $removePower;
    public bool $removeTemperature;
    public bool $removeSensors;
    public bool $removeVendorMetadata;
    public bool $includeEle;
    public bool $includeTime;
    public bool $includeSensors;

    public function __construct(
        bool $clean = false,
        bool $stripExtensions = false,
        bool $removeHeartRate = false,
        bool $removeCadence = false,
        bool $removePower = false,
        bool $removeTemperature = false,
        bool $removeSensors = false,
        bool $removeVendorMetadata = false,
        bool $includeEle = true,
        bool $includeTime = true,
        bool $includeSensors = false
    ) {
        $this->clean =$clean;
        $this->stripExtensions =$stripExtensions;
        $this->removeHeartRate =$removeHeartRate;
        $this->removeCadence =$removeCadence;
        $this->removePower =$removePower;
        $this->removeTemperature =$removeTemperature;
        $this->removeSensors =$removeSensors;
        $this->removeVendorMetadata =$removeVendorMetadata;
        $this->includeEle =$includeEle;
        $this->includeTime =$includeTime;
        $this->includeSensors =$includeSensors;
    }

    public static function preserve(): self
    {
        return new self();
    }

    public static function cleanDefault(): self
    {
        return new self(
            clean: true,
            removeHeartRate: true,
            removeCadence: true,
            removePower: true,
            removeTemperature: true,
            removeSensors: true,
            includeEle: true,
            includeTime: true,
            includeSensors: false
        );
    }

    public static function minimal(): self
    {
        return new self(
            clean: true,
            stripExtensions: true,
            removeHeartRate: true,
            removeCadence: true,
            removePower: true,
            removeTemperature: true,
            removeSensors: true,
            removeVendorMetadata: true,
            includeEle: false,
            includeTime: false,
            includeSensors: false
        );
    }

    public static function withSensors(): self
    {
        return new self(
            includeEle: true,
            includeTime: true,
            includeSensors: true
        );
    }

    public static function stripExtensions(): self
    {
        return new self(
            clean: true,
            stripExtensions: true,
            includeEle: true,
            includeTime: true,
            includeSensors: false
        );
    }

    public function shouldClean(): bool
    {
        return $this->clean
            || $this->stripExtensions
            || $this->removeHeartRate
            || $this->removeCadence
            || $this->removePower
            || $this->removeTemperature
            || $this->removeSensors
            || $this->removeVendorMetadata;
    }

    public function applyRemoveList(string $raw): self
    {
        $this->clean = true;
        foreach (explode(',', strtolower($raw)) as$item) {
            $token = trim($item);
            if ($token === '') {
                continue;
            }
            match ($token) {
                'heart-rate', 'hr' => $this->removeHeartRate = true,
                'cadence', 'cad' => $this->removeCadence = true,
                'power' => $this->removePower = true,
                'temperature', 'temp', 'atemp' => $this->removeTemperature = true,
                'sensors' => $this->removeSensors = true,
                'vendor' => $this->removeVendorMetadata = true,
                'ele', 'elevation' => $this->includeEle = false,
                'time' => $this->includeTime = false,
                default => throw new \InvalidArgumentException("Unknown remove target: {$token}"),
            };
        }
        return $this;
    }

    public function applyKeepSensors(string $raw): self
    {
        $this->includeSensors = true;
        $this->removeHeartRate = true;
        $this->removeCadence = true;
        $this->removePower = true;
        $this->removeTemperature = true;

        foreach (explode(',', strtolower($raw)) as$item) {
            $token = trim($item);
            if ($token === '') {
                continue;
            }
            match ($token) {
                'heart-rate', 'hr' => $this->removeHeartRate = false,
                'cadence', 'cad' => $this->removeCadence = false,
                'power' => $this->removePower = false,
                'temperature', 'temp', 'atemp' => $this->removeTemperature = false,
                default => throw new \InvalidArgumentException("Unknown sensor name: {$token}"),
            };
        }

        if (
            $this->removeHeartRate
            && $this->removeCadence
            && $this->removePower
            && $this->removeTemperature
        ) {
            $this->includeSensors = false;
        }

        return $this;
    }

    public function wantsAnySensor(): bool
    {
        if (!$this->includeSensors || $this->stripExtensions) {
            return false;
        }
        return !$this->removeHeartRate
            || !$this->removeCadence
            || !$this->removePower
            || !$this->removeTemperature;
    }
}