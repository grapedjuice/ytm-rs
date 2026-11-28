import test from 'node:test';
import assert from 'node:assert/strict';
import { parseBrowseResponse, parseNextQueueResponse, parseResponsiveListItem } from './innertube-parser';

test('parseResponsiveListItem extracts videoId, title, artist, explicit badge, and 544px cover', () => {
  const track = parseResponsiveListItem({
    musicResponsiveListItemRenderer: {
      playlistItemData: { videoId: 'eVli-tstM5E' },
      badges: [{ musicInlineBadgeRenderer: { icon: { iconType: 'MUSIC_EXPLICIT_BADGE' } } }],
      thumbnail: {
        musicThumbnailRenderer: {
          thumbnail: {
            thumbnails: [
              { url: 'https://lh3.googleusercontent.com/abc=w120-h120-l90-rj', width: 120 },
            ],
          },
        },
      },
      flexColumns: [
        { musicResponsiveListItemFlexColumnRenderer: { text: { runs: [{ text: 'Espresso' }] } } },
        {
          musicResponsiveListItemFlexColumnRenderer: {
            text: { runs: [{ text: 'Sabrina Carpenter' }, { text: ' • ' }, { text: '1.4B plays' }] },
          },
        },
      ],
      fixedColumns: [{ musicResponsiveListItemFixedColumnRenderer: { text: { runs: [{ text: '2:55' }] } } }],
    },
  });

  assert.ok(track);
  assert.equal(track.id, 'eVli-tstM5E');
  assert.equal(track.title, 'Espresso');
  assert.equal(track.artist, 'Sabrina Carpenter');
  assert.equal(track.durationSec, 175);
  assert.equal(track.isExplicit, true);
  assert.ok(track.thumbnail.includes('w544-h544'));
});

test('parseBrowseResponse parses chips and shelves cleanly', () => {
  const sample = {
    contents: {
      singleColumnBrowseResultsRenderer: {
        tabs: [
          {
            tabRenderer: {
              content: {
                sectionListRenderer: {
                  header: {
                    chipCloudRenderer: {
                      chips: [
                        {
                          chipCloudChipRenderer: {
                            text: { runs: [{ text: 'Energize' }] },
                            navigationEndpoint: { browseEndpoint: { browseId: 'FEmusic_moods', params: 'xyz' } },
                          },
                        },
                      ],
                    },
                  },
                  contents: [
                    {
                      musicCarouselShelfRenderer: {
                        header: { musicCarouselShelfBasicHeaderRenderer: { title: { runs: [{ text: 'Quick picks' }] } } },
                        contents: [
                          {
                            musicTwoRowItemRenderer: {
                              title: { runs: [{ text: 'Chill Mix' }] },
                              subtitle: { runs: [{ text: 'YouTube Music' }] },
                              navigationEndpoint: { browseEndpoint: { browseId: 'VL123' } },
                            },
                          },
                        ],
                      },
                    },
                  ],
                },
              },
            },
          },
        ],
      },
    },
  };

  const res = parseBrowseResponse(sample);
  assert.equal(res.chips.length, 1);
  assert.equal(res.chips[0].title, 'Energize');
  assert.equal(res.shelves.length, 1);
  assert.equal(res.shelves[0].cards?.[0].id, 'VL123');
});

test('parseNextQueueResponse extracts radio queue tracks', () => {
  const tracks = parseNextQueueResponse({
    contents: {
      singleColumnMusicWatchNextResultsRenderer: {
        tabbedRenderer: {
          watchNextTabbedResultsRenderer: {
            tabs: [
              {
                tabRenderer: {
                  content: {
                    musicQueueRenderer: {
                      content: {
                        playlistPanelRenderer: {
                          contents: [
                            {
                              playlistPanelVideoRenderer: {
                                videoId: 'kPa7bsKwL-c',
                                title: { runs: [{ text: 'Die With A Smile' }] },
                                shortBylineText: { runs: [{ text: 'Lady Gaga & Bruno Mars' }] },
                                lengthText: { runs: [{ text: '4:12' }] },
                              },
                            },
                          ],
                        },
                      },
                    },
                  },
                },
              },
            ],
          },
        },
      },
    },
  });
  assert.equal(tracks.length, 1);
  assert.equal(tracks[0].durationSec, 252);
});
