// Small C interface to LibRaw, used by src/raw.rs.
#include "libraw/libraw.h"
#include <cstring>
#include <new>

struct PpvInfo {
  int width, height, flip, thumbs, iso, year_unused;
  float shutter, aperture, focal;
  long long time;
  double lat, lon;
  int has_gps;
  char make[64], model[64], lens[128];
};
struct PpvThumb { int width, height, jpeg; };

extern "C" {
void *ppv_open(const unsigned char *data, size_t len, int *err) {
  LibRaw *r = new (std::nothrow) LibRaw();
  if (!r) { *err = -1; return nullptr; }
  *err = r->open_buffer((void *)data, len);
  if (*err) { delete r; return nullptr; }
  return r;
}
void ppv_close(void *h) { delete (LibRaw *)h; }

void ppv_info(void *h, PpvInfo *o) {
  LibRaw *r = (LibRaw *)h;
  auto &d = r->imgdata;
  memset(o, 0, sizeof *o);
  o->width = d.sizes.width; o->height = d.sizes.height; o->flip = d.sizes.flip;
  o->thumbs = d.thumbs_list.thumbcount;
  o->iso = (int)d.other.iso_speed; o->shutter = d.other.shutter; o->aperture = d.other.aperture; o->focal = d.other.focal_len;
  o->time = (long long)d.other.timestamp;
  strncpy(o->make, d.idata.make, 63); strncpy(o->model, d.idata.model, 63); strncpy(o->lens, d.lens.Lens, 127);
  auto &g = d.other.parsed_gps;
  if (g.gpsparsed && (g.latitude[0] || g.longitude[0])) {
    o->has_gps = 1;
    o->lat = g.latitude[0] + g.latitude[1] / 60.0 + g.latitude[2] / 3600.0; if (g.latref == 'S') o->lat = -o->lat;
    o->lon = g.longitude[0] + g.longitude[1] / 60.0 + g.longitude[2] / 3600.0; if (g.longref == 'W') o->lon = -o->lon;
  }
}
void ppv_thumb_info(void *h, int i, PpvThumb *o) {
  auto &t = ((LibRaw *)h)->imgdata.thumbs_list.thumblist[i];
  o->width = t.twidth; o->height = t.theight;
  o->jpeg = t.tformat == LIBRAW_INTERNAL_THUMBNAIL_JPEG;
}
// Unpacks preview i. kind: 1 JPEG bytes, 2 RGB pixels.
int ppv_thumb(void *h, int i, const unsigned char **p, size_t *len, int *w, int *ht, int *kind) {
  LibRaw *r = (LibRaw *)h;
  int e = i < 0 ? r->unpack_thumb() : r->unpack_thumb_ex(i);
  if (e) return e;
  auto &t = r->imgdata.thumbnail;
  *p = (const unsigned char *)t.thumb; *len = t.tlength; *w = t.twidth; *ht = t.theight;
  *kind = t.tformat == LIBRAW_THUMBNAIL_JPEG ? 1 : (t.tformat == LIBRAW_THUMBNAIL_BITMAP && t.tcolors == 3) ? 2 : 0;
  return *kind ? 0 : -2;
}
// Develops the sensor data to 8 bit sRGB. Free the result with ppv_free.
int ppv_develop(void *h, int half, unsigned char **p, int *w, int *ht) {
  LibRaw *r = (LibRaw *)h;
  auto &o = r->imgdata.params;
  o.use_camera_wb = 1; o.output_color = 1; o.output_bps = 8; o.half_size = half; o.no_auto_bright = 1;
  o.gamm[0] = 1 / 2.4; o.gamm[1] = 12.92; o.user_qual = 3; o.highlight = 0;
  int e = r->unpack(); if (e) return e;
  e = r->dcraw_process(); if (e) return e;
  libraw_processed_image_t *m = r->dcraw_make_mem_image(&e);
  if (!m) return e ? e : -1;
  if (m->colors != 3 || m->bits != 8) { LibRaw::dcraw_clear_mem(m); return -3; }
  *w = m->width; *ht = m->height;
  size_t n = (size_t)m->width * m->height * 3;
  *p = (unsigned char *)malloc(n); if (*p) memcpy(*p, m->data, n);
  LibRaw::dcraw_clear_mem(m);
  return *p ? 0 : -1;
}
void ppv_free(unsigned char *p) { free(p); }
}
